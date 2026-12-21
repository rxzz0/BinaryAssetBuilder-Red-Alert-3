use super::{BORDER, Block, Pixel, STRIDE, TILE_SIZE, hash_source_file};
use crate::compile::build_log;
use std::collections::HashMap;
use std::fs::{self, File};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

const LEVELS: usize = 4;
const MAX_TILES: usize = 512;
const MAX_SOURCE_BYTES: usize = 128 * 1024 * 1024;
const MAX_ATLAS_CACHE_BYTES: u64 = 1024 * 1024 * 1024;

macro_rules! encoder_sources {
    ($($name:literal),* $(,)?) => {
        [$(($name, include_bytes!(concat!("../", $name)).as_slice())),*]
    };
}

/// Every source file that shapes a cached atlas, relative to `src/compile`.
/// The recipe in each cache file already covers the input images.
const ENCODER_SOURCES: [(&str, &[u8]); 7] = encoder_sources![
    "terrain_atlas.rs",
    "terrain_atlas/bc3_fit.rs",
    "terrain_atlas/tile_cache.rs",
    "texture.rs",
    "texture/bc1.rs",
    "texture/bc3_alpha.rs",
    "texture/resize.rs",
];

/// Cached atlases stay valid across compiler builds until the encoder code changes.
const ENCODER_VERSION: u64 = {
    // FNV-1a, evaluated at compile time so the sources are not embedded. Carriage
    // returns are skipped so LF and CRLF checkouts of the same code share the cache.
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    let mut file = 0;
    while file <= ENCODER_SOURCES.len() {
        let bytes = if file < ENCODER_SOURCES.len() {
            ENCODER_SOURCES[file].1
        } else {
            std::env::consts::ARCH.as_bytes()
        };
        let mut index = 0;
        while index < bytes.len() {
            if bytes[index] != b'\r' {
                hash = (hash ^ bytes[index] as u64).wrapping_mul(0x0100_0000_01b3);
            }
            index += 1;
        }
        file += 1;
    }
    hash
};

pub(super) fn shared_area(level: usize) -> Option<(usize, usize)> {
    match level {
        0 => Some((BORDER, BORDER + TILE_SIZE)),
        // Edge blocks see adjacent tiles through the triangle filter.
        1..LEVELS => Some((4, (STRIDE >> level) - 4)),
        // At level four the tile width is no longer a multiple of a BC3 block.
        _ => None,
    }
}

pub(in crate::compile) struct TileCache {
    tiles: Mutex<HashMap<PathBuf, Arc<TileBlocks>>>,
    sources: Mutex<SourceCache>,
    pub(super) atlases: Option<AtlasCache>,
}

#[derive(Default)]
struct SourceCache {
    images: HashMap<PathBuf, Arc<TerrainSource>>,
    bytes: usize,
}

pub(super) struct TerrainSource {
    pub(super) bytes: Vec<u8>,
    pub(super) ea_hash: u32,
    pub(super) content_hash: u64,
}

impl TerrainSource {
    pub(super) fn read(path: &Path) -> io::Result<Arc<Self>> {
        let mut bytes = Vec::new();
        let ea_hash = hash_source_file(path, &mut bytes)?;
        let content_hash = digest(bytes.as_slice());
        Ok(Arc::new(Self {
            bytes,
            ea_hash,
            content_hash,
        }))
    }
}

impl TileCache {
    pub(in crate::compile) fn new(references: &Path) -> Self {
        Self {
            tiles: Mutex::default(),
            sources: Mutex::default(),
            atlases: AtlasCache::open(references).ok(),
        }
    }

    pub(super) fn source(&self, image: &Path) -> io::Result<Arc<TerrainSource>> {
        let cached = self.sources.lock().unwrap().images.get(image).cloned();
        if let Some(source) = cached {
            build_log::record_source(image);
            return Ok(source);
        }
        let source = TerrainSource::read(image)?;
        let mut sources = self.sources.lock().unwrap();
        if let Some(existing) = sources.images.get(image) {
            return Ok(existing.clone());
        }
        if source.bytes.capacity() <= MAX_SOURCE_BYTES - sources.bytes {
            sources.bytes += source.bytes.capacity();
            sources.images.insert(image.to_owned(), source.clone());
        }
        Ok(source)
    }

    pub(super) fn tile(&self, image: PathBuf, pixels: &[Pixel]) -> Option<Arc<TileBlocks>> {
        let mut tiles = self.tiles.lock().unwrap();
        if let Some(tile) = tiles.get(&image) {
            return (tile.pixels == pixels).then(|| tile.clone());
        }
        if tiles.len() >= MAX_TILES {
            return None;
        }
        let tile = Arc::new(TileBlocks {
            pixels: pixels.to_vec(),
            levels: std::array::from_fn(|_| OnceLock::new()),
        });
        tiles.insert(image, tile.clone());
        Some(tile)
    }
}

pub(super) struct TileBlocks {
    pixels: Vec<Pixel>,
    levels: [OnceLock<Vec<Block>>; LEVELS],
}

impl TileBlocks {
    pub(super) fn level(&self, level: usize, encode: impl FnOnce() -> Vec<Block>) -> &[Block] {
        self.levels[level].get_or_init(encode)
    }
}

pub(super) struct AtlasCache {
    directory: PathBuf,
    remaining: AtomicU64,
}

impl AtlasCache {
    fn open(references: &Path) -> io::Result<Self> {
        let directory = references.join("cache/rust-terrain-atlases");
        fs::create_dir_all(&directory)?;
        let used = fs::read_dir(&directory)?
            .filter_map(Result::ok)
            .filter_map(|entry| entry.metadata().ok())
            .fold(0u64, |total, file| total.saturating_add(file.len()));
        Ok(Self {
            remaining: AtomicU64::new(MAX_ATLAS_CACHE_BYTES.saturating_sub(used)),
            directory,
        })
    }

    pub(super) fn slot(&self, path: &Path, name: &str) -> PathBuf {
        let key = digest(&(path.as_os_str(), name));
        self.directory.join(format!("{key:016x}.atlas"))
    }

    pub(super) fn append(
        &self,
        slot: &Path,
        recipe: &[u8],
        length: usize,
        payload: &mut Vec<u8>,
    ) -> bool {
        let Ok(mut file) = File::open(slot) else {
            return false;
        };
        let mut header = vec![0; 16 + recipe.len()];
        if file.read_exact(&mut header).is_err()
            || header[..8] != ENCODER_VERSION.to_le_bytes()
            || header[16..] != *recipe
        {
            return false;
        }
        let start = payload.len();
        let read = file.take((length + 1) as u64).read_to_end(payload);
        if read.is_ok_and(|bytes| bytes == length)
            && header[8..16] == digest(&payload[start..]).to_le_bytes()
        {
            return true;
        }
        payload.truncate(start);
        false
    }

    pub(super) fn save(&self, slot: &Path, recipe: &[u8], dds: &[u8]) {
        let length = (16 + recipe.len() + dds.len()) as u64;
        let previous = fs::symlink_metadata(slot)
            .ok()
            .filter(|file| file.is_file());
        let extra = length.saturating_sub(previous.map_or(0, |file| file.len()));
        if self
            .remaining
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |count| {
                count.checked_sub(extra)
            })
            .is_err()
        {
            return;
        }
        let temp = slot.with_extension(format!("{}.tmp", std::process::id()));
        let write = || -> io::Result<()> {
            let mut file = File::options().write(true).create_new(true).open(&temp)?;
            let result = (|| {
                file.write_all(&ENCODER_VERSION.to_le_bytes())?;
                file.write_all(&digest(dds).to_le_bytes())?;
                file.write_all(recipe)?;
                file.write_all(dds)
            })();
            drop(file);
            let result = result.and_then(|()| fs::rename(&temp, slot));
            if result.is_err() {
                let _ = fs::remove_file(&temp);
            }
            result
        };
        if write().is_err() {
            self.remaining.fetch_add(extra, Ordering::Relaxed);
        }
    }
}

pub(super) fn digest(data: &(impl Hash + ?Sized)) -> u64 {
    let mut hash = DefaultHasher::new();
    data.hash(&mut hash);
    hash.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encoder_version_covers_every_encoder_source() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/compile");
        let mut files = vec!["terrain_atlas.rs".to_owned(), "texture.rs".to_owned()];
        for directory in ["terrain_atlas", "texture"] {
            for entry in fs::read_dir(root.join(directory)).unwrap() {
                let name = entry.unwrap().file_name().into_string().unwrap();
                files.push(format!("{directory}/{name}"));
            }
        }
        let mut listed: Vec<_> = ENCODER_SOURCES
            .iter()
            .map(|(name, _)| name.to_string())
            .collect();
        files.sort();
        listed.sort();
        assert_eq!(files, listed);
    }

    #[test]
    fn cached_atlas_needs_the_same_encoder_and_recipe() {
        let references =
            std::env::temp_dir().join(format!("bab-atlas-cache-{}", std::process::id()));
        let cache = AtlasCache::open(&references).unwrap();
        let slot = cache.slot(Path::new("map.xml"), "Atlas");
        cache.save(&slot, b"recipe", b"dds");
        let mut payload = vec![7];
        assert!(cache.append(&slot, b"recipe", 3, &mut payload));
        assert_eq!(payload, b"\x07dds");
        assert!(!cache.append(&slot, b"other!", 3, &mut payload));
        let mut stale = fs::read(&slot).unwrap();
        stale[..8].copy_from_slice(&(ENCODER_VERSION ^ 1).to_le_bytes());
        fs::write(&slot, stale).unwrap();
        assert!(!cache.append(&slot, b"recipe", 3, &mut payload));
        assert_eq!(payload, b"\x07dds");
        fs::remove_dir_all(references).unwrap();
    }
}
