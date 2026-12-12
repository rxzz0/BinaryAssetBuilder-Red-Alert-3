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
    executable: u64,
    remaining: AtomicU64,
}

impl AtlasCache {
    fn open(references: &Path) -> io::Result<Self> {
        let directory = references.join("cache/rust-terrain-atlases");
        fs::create_dir_all(&directory)?;
        let mut executable = DefaultHasher::new();
        let mut file = File::open(std::env::current_exe()?)?;
        let mut buf = vec![0; 64 * 1024];
        loop {
            let count = file.read(&mut buf)?;
            if count == 0 {
                break;
            }
            executable.write(&buf[..count]);
        }
        let used = fs::read_dir(&directory)?
            .filter_map(Result::ok)
            .filter_map(|entry| entry.metadata().ok())
            .fold(0u64, |total, file| total.saturating_add(file.len()));
        Ok(Self {
            executable: executable.finish(),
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
            || header[..8] != self.executable.to_le_bytes()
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
                file.write_all(&self.executable.to_le_bytes())?;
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
