use super::{AssetReference, CompiledAsset, CustomData, ea_text_encoding, write_xml};
use crate::manifest::AssetId;
use roxmltree::Node;
use std::collections::HashSet;
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

pub(crate) struct AssetCache {
    session: PathBuf,
    build: Option<PathBuf>,
    seen: Mutex<HashSet<String>>,
    executable: u64,
}

impl AssetCache {
    pub(crate) fn open(output: &Path, scope: &Path) -> Option<Self> {
        let session = output.join("session-cache").join(digest(&scope));
        prepare_directory(&session).ok()?;
        let build = output.join("cache/rust-assets");
        let build = prepare_directory(&build).ok().map(|()| build);
        static EXECUTABLE: OnceLock<Option<u64>> = OnceLock::new();
        let executable = (*EXECUTABLE.get_or_init(|| executable_fingerprint().ok()))?;
        Some(Self {
            session,
            build,
            seen: Mutex::default(),
            executable,
        })
    }

    pub(super) fn xml(
        &self,
        node: Node<'_, '_>,
        path: &Path,
        source: &str,
        build_cacheable: bool,
        encode: impl FnOnce() -> io::Result<CompiledAsset>,
    ) -> io::Result<CompiledAsset> {
        let mut xml = String::new();
        write_xml(node, true, &mut xml);
        let encoding = ea_text_encoding(path)? as u8;
        let mut tree = DefaultHasher::new();
        for descendant in node.descendants() {
            (descendant.node_type() as u8).hash(&mut tree);
            descendant.tag_name().namespace().hash(&mut tree);
            descendant.text().hash(&mut tree);
            for attr in descendant.attributes() {
                attr.namespace().hash(&mut tree);
            }
        }
        self.asset(
            (
                "xml",
                encoding,
                xml,
                tree.finish(),
                super::static_assets::audio_schema_cache_key(),
            ),
            source,
            build_cacheable,
            encode,
        )
    }

    pub(super) fn with_source(
        &self,
        inputs: impl Hash,
        bytes: Vec<u8>,
        source: &str,
        build_cacheable: bool,
        encode: impl FnOnce(Vec<u8>) -> io::Result<CompiledAsset>,
    ) -> io::Result<CompiledAsset> {
        let content = digest(&bytes.as_slice());
        self.asset((inputs, content), source, build_cacheable, || encode(bytes))
    }

    pub(super) fn asset(
        &self,
        inputs: impl Hash,
        source: &str,
        build_cacheable: bool,
        encode: impl FnOnce() -> io::Result<CompiledAsset>,
    ) -> io::Result<CompiledAsset> {
        let key = digest(&(self.executable, inputs));
        let session = self.session.join(&key);
        let shared = self
            .build
            .as_ref()
            .filter(|_| build_cacheable)
            .map(|build| build.join(&key));
        let load = |path: &Path| {
            let bytes = fs::read(path).ok()?;
            decode(&bytes, source)
        };
        let asset = if let Some(asset) = load(&session) {
            asset
        } else if let Some(path) = shared.as_deref()
            && let Some(asset) = load(path)
        {
            if fs::hard_link(path, &session).is_err()
                && let Some(bytes) = encode_record(&asset)
            {
                let _ = atomic_write(&session, &bytes);
            }
            asset
        } else {
            let asset = encode()?;
            if let Some(bytes) = encode_record(&asset) {
                if let Some(path) = shared.as_deref() {
                    let _ = atomic_write(path, &bytes);
                    if fs::hard_link(path, &session).is_err() && !session.is_file() {
                        let _ = atomic_write(&session, &bytes);
                    }
                } else {
                    let _ = atomic_write(&session, &bytes);
                }
            }
            asset
        };
        self.seen.lock().unwrap().insert(key);
        Ok(asset)
    }

    pub(crate) fn finish(&self) {
        let seen = self.seen.lock().unwrap();
        if let Ok(entries) = fs::read_dir(&self.session) {
            for entry in entries.flatten() {
                let name = entry.file_name();
                if let Some(name) = name.to_str()
                    && name.len() == 32
                    && name.bytes().all(|byte| byte.is_ascii_hexdigit())
                    && !seen.contains(name)
                {
                    let _ = fs::remove_file(entry.path());
                }
            }
        }
    }
}

fn prepare_directory(path: &Path) -> io::Result<()> {
    for directory in path.ancestors() {
        match fs::symlink_metadata(directory) {
            Ok(metadata) if redirected(&metadata) => {
                return Err(io::Error::other("redirected asset cache"));
            }
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
    }
    fs::create_dir_all(path)
}

fn redirected(metadata: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        metadata.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    metadata.is_symlink()
}

fn atomic_write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    // Create a unique sibling so readers see only complete records.
    let temporary = path.with_extension(format!(
        "tmp-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let result = (|| {
        let mut file = fs::File::create_new(&temporary)?;
        file.write_all(bytes)?;
        drop(file);
        fs::rename(&temporary, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(temporary);
    }
    result
}

fn executable_fingerprint() -> io::Result<u64> {
    let mut hash = DefaultHasher::new();
    let mut file = fs::File::open(std::env::current_exe()?)?;
    let mut buffer = vec![0; 128 * 1024];
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 {
            return Ok(hash.finish());
        }
        hash.write(&buffer[..count]);
    }
}

fn digest(value: &impl Hash) -> String {
    let one = fingerprint((value, 0x6173_7365_742d_6b31u64));
    let two = fingerprint((0x6173_7365_742d_6b32u64, value));
    format!("{one:016x}{two:016x}")
}

fn fingerprint(value: impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

fn encode_record(asset: &CompiledAsset) -> Option<Vec<u8>> {
    let mut record = vec![asset.sort_order, u8::from(asset.tokenized)];
    for word in [
        asset.id.type_id,
        asset.id.instance_id,
        asset.type_hash,
        asset.instance_hash,
    ] {
        record.extend_from_slice(&word.to_le_bytes());
    }
    put(&mut record, asset.name.as_bytes())?;
    for bytes in [&asset.payload, &asset.relocations, &asset.imports] {
        put(&mut record, bytes)?;
    }
    let references = [&asset.references, &asset.weak_references];
    for references in references {
        record.extend_from_slice(&u32::try_from(references.len()).ok()?.to_le_bytes());
        for reference in references {
            record.extend_from_slice(&reference.id.type_id.to_le_bytes());
            record.extend_from_slice(&reference.id.instance_id.to_le_bytes());
            record.push(u8::from(reference.external_type.is_some()));
            if let Some(id) = reference.external_type {
                record.extend_from_slice(&id.to_le_bytes());
            }
            record.push(u8::from(reference.name.is_some()));
            if let Some(name) = &reference.name {
                put(&mut record, name.as_bytes())?;
            }
        }
    }
    match &asset.custom_data {
        None => record.push(0),
        Some(CustomData::Bytes(bytes)) => {
            record.push(1);
            put(&mut record, bytes)?;
        }
        Some(CustomData::Source(..)) => return None,
    }
    let checksum = fingerprint(&record);
    record.extend_from_slice(&checksum.to_le_bytes());
    Some(record)
}

fn put(out: &mut Vec<u8>, value: &[u8]) -> Option<()> {
    out.extend_from_slice(&u32::try_from(value.len()).ok()?.to_le_bytes());
    out.extend_from_slice(value);
    Some(())
}

fn decode(record: &[u8], source: &str) -> Option<CompiledAsset> {
    let (record, checksum) = record.split_last_chunk::<8>()?;
    if fingerprint(record) != u64::from_le_bytes(*checksum) {
        return None;
    }
    let mut record = Record(record);
    let sort_order = record.byte()?;
    let tokenized = record.flag()?;
    let id = record.id()?;
    let type_hash = record.word()?;
    let instance_hash = record.word()?;
    let name = record.string()?;
    let payload = record.bytes()?.to_vec();
    let relocations = record.bytes()?.to_vec();
    let imports = record.bytes()?.to_vec();
    let references = record.references()?;
    let weak_references = record.references()?;
    let custom_data = if record.flag()? {
        Some(CustomData::Bytes(record.bytes()?.to_vec()))
    } else {
        None
    };
    record.0.is_empty().then(|| CompiledAsset {
        id,
        type_hash,
        instance_hash,
        name,
        source: source.to_owned(),
        payload,
        relocations,
        imports,
        references,
        weak_references,
        custom_data,
        tokenized,
        sort_order,
    })
}

struct Record<'a>(&'a [u8]);

impl<'a> Record<'a> {
    fn byte(&mut self) -> Option<u8> {
        self.0.split_off_first().copied()
    }

    fn flag(&mut self) -> Option<bool> {
        match self.byte()? {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }

    fn word(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.0.split_off(..4)?.try_into().ok()?))
    }

    fn id(&mut self) -> Option<AssetId> {
        Some(AssetId {
            type_id: self.word()?,
            instance_id: self.word()?,
        })
    }

    fn bytes(&mut self) -> Option<&'a [u8]> {
        let size = self.word()? as usize;
        self.0.split_off(..size)
    }

    fn string(&mut self) -> Option<String> {
        Some(std::str::from_utf8(self.bytes()?).ok()?.to_owned())
    }

    fn references(&mut self) -> Option<Vec<AssetReference>> {
        let count = self.word()? as usize;
        if count > self.0.len() / 10 {
            return None;
        }
        (0..count)
            .map(|_| {
                let id = self.id()?;
                let external_type = if self.flag()? {
                    Some(self.word()?)
                } else {
                    None
                };
                let name = if self.flag()? {
                    Some(self.string()?.into_boxed_str())
                } else {
                    None
                };
                Some(AssetReference {
                    id,
                    external_type,
                    name,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn reuses_art_after_removal_and_prunes_session_only_assets() {
        let root = std::env::temp_dir().join(format!(
            "bab-asset-cache-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let fixture = || {
            let xml =
                r#"<ArmorTemplate xmlns="uri:ea.com:eala:asset" id="Fixture" Default="100%"/>"#;
            let document = roxmltree::Document::parse(xml).unwrap();
            super::super::static_assets::compile_asset(
                document.root_element(),
                Path::new("Armor.xml"),
                "DATA:armor.xml",
            )
        };
        let open = || AssetCache::open(&root, Path::new("mods/Test/Data")).unwrap();
        let cache = open();
        let art = cache
            .asset("art-v1", "DATA:art.xml", true, fixture)
            .unwrap();
        cache
            .asset("xml-v1", "DATA:armor.xml", false, fixture)
            .unwrap();
        cache.finish();
        assert_eq!(fs::read_dir(&cache.session).unwrap().count(), 2);

        let cache = open();
        let reused = cache
            .asset("art-v1", "DATA:art-renamed.xml", true, || {
                panic!("expected session hit")
            })
            .unwrap();
        assert_eq!(reused.source, "DATA:art-renamed.xml");
        assert_eq!(reused.payload, art.payload);
        cache
            .asset("art-v2", "DATA:art.xml", true, fixture)
            .unwrap();
        cache.finish();
        assert_eq!(fs::read_dir(&cache.session).unwrap().count(), 2);

        let cache = open();
        cache.finish();
        assert_eq!(fs::read_dir(&cache.session).unwrap().count(), 0);
        let rebuilt = cache
            .asset("art-v1", "DATA:art.xml", true, || {
                panic!("expected build cache hit")
            })
            .unwrap();
        assert_eq!(rebuilt.payload, art.payload);
        cache
            .asset("xml-v1", "DATA:armor.xml", false, fixture)
            .unwrap();
        cache.finish();
        assert_eq!(
            fs::read_dir(cache.build.as_ref().unwrap()).unwrap().count(),
            2
        );
        fs::remove_dir_all(&root).unwrap();
    }
}
