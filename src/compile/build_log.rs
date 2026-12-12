use super::CompiledAsset;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{self, Display, Write as _};
use std::fs::{File, OpenOptions};
use std::io::{self, BufWriter, Write as _};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

thread_local! {
    static STREAM_LOG: RefCell<Option<String>> = const { RefCell::new(None) };
}

fn enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED
        .get_or_init(|| std::env::var_os("BAB_DETAILED_BUILDLOG").is_some_and(|value| value == "1"))
}

fn live() -> bool {
    static LIVE: OnceLock<bool> = OnceLock::new();
    *LIVE.get_or_init(|| std::env::var_os("BAB_LIVE_BUILDLOG").is_some_and(|value| value == "1"))
}

// Keep batch logs ordered for callers that do not request live output.
pub(crate) fn capture<T>(run: impl FnOnce() -> T) -> (T, String) {
    if !enabled() || live() {
        return (run(), String::new());
    }
    STREAM_LOG.set(Some(String::new()));
    (run(), STREAM_LOG.take().unwrap())
}

pub(crate) fn write_log(log: &str) {
    if !log.is_empty() {
        write_message(format_args!("{log}"));
    }
}

fn stream_message(message: fmt::Arguments<'_>) {
    STREAM_LOG.with_borrow_mut(|buffer| {
        if let Some(buffer) = buffer {
            let _ = buffer.write_fmt(message);
        } else {
            write_message(message);
        }
    });
}

// ModStudio can save detailed trace records without sending each one through its UI.
static DETAIL_FILE: OnceLock<Mutex<Option<DetailFile>>> = OnceLock::new();

struct SourceReport {
    path: Option<PathBuf>,
    show_xml: bool,
    sources: Mutex<BTreeSet<PathBuf>>,
}

fn source_report() -> Option<&'static SourceReport> {
    static REPORT: OnceLock<Option<SourceReport>> = OnceLock::new();
    REPORT
        .get_or_init(|| {
            let path = std::env::var_os("BAB_BUILD_SOURCE_REPORT")
                .filter(|path| !path.is_empty())
                .map(PathBuf::from);
            let show_xml = !enabled()
                && std::env::var_os("BAB_XML_BUILDLOG").is_some_and(|value| value == "1");
            (path.is_some() || show_xml).then(|| SourceReport {
                path,
                show_xml,
                sources: Mutex::default(),
            })
        })
        .as_ref()
}

pub(super) fn record_source(path: &Path) {
    if let Some(report) = source_report() {
        let new_source = report.sources.lock().unwrap().insert(path.to_path_buf());
        if new_source && report.show_xml && live() && is_xml(path) {
            let _ = writeln!(io::stdout().lock(), "{}", path.display());
        }
    }
}

fn is_xml(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("xml"))
}

pub(super) fn finish_source_report(success: bool) -> io::Result<()> {
    if let Some(report) = source_report() {
        let sources = report.sources.lock().unwrap();
        if report.show_xml && !live() {
            let mut output = io::stdout().lock();
            for path in sources.iter().filter(|path| is_xml(path)) {
                writeln!(output, "{}", path.display())?;
            }
            output.flush()?;
        }
        if success && let Some(path) = &report.path {
            let file = OpenOptions::new().create(true).append(true).open(path)?;
            let mut writer = BufWriter::new(file);
            for path in &*sources {
                writeln!(writer, "{}", path.display())?;
            }
            writer.flush()?;
        }
    }
    Ok(())
}

struct DetailFile {
    writer: BufWriter<File>,
    last_flush: Instant,
}

fn write_message(message: fmt::Arguments<'_>) {
    let detail = DETAIL_FILE.get_or_init(|| {
        Mutex::new(
            std::env::var_os("BAB_DETAILED_LOG_FILE")
                .filter(|path| !path.is_empty())
                .and_then(
                    |path| match OpenOptions::new().create(true).append(true).open(&path) {
                        Ok(file) => Some(DetailFile {
                            writer: BufWriter::with_capacity(64 * 1024, file),
                            last_flush: Instant::now(),
                        }),
                        Err(error) => {
                            eprintln!("Warning: Could not open detailed log {path:?}. {error}");
                            None
                        }
                    },
                ),
        )
    });
    let mut detail = detail.lock().unwrap();
    if let Some(file) = detail.as_mut() {
        let result = file.writer.write_fmt(message).and_then(|()| {
            if file.last_flush.elapsed() >= Duration::from_millis(250) {
                file.last_flush = Instant::now();
                file.writer.flush()?;
            }
            Ok(())
        });
        match result {
            Ok(()) => return,
            Err(error) => {
                eprintln!("Warning: Could not write the detailed build log. {error}");
                *detail = None;
            }
        }
    }
    let _ = io::stdout().lock().write_fmt(message);
}

pub(super) fn finish_detailed_log() {
    if let Some(detail) = DETAIL_FILE.get()
        && let Some(mut file) = detail.lock().unwrap().take()
        && let Err(error) = file.writer.flush()
    {
        eprintln!("Warning: Could not flush the detailed build log. {error}");
    }
}

pub(super) struct BuildLog {
    start: Instant,
    stream: String,
    stats: BTreeMap<String, AssetStats>,
}

#[derive(Default)]
struct AssetStats {
    count: u32,
    total: Duration,
    longest: Duration,
    slowest: String,
}

impl BuildLog {
    pub(super) fn start(input: &Path, root: &Path) -> Option<Self> {
        if !enabled() {
            return None;
        }
        let stream = input
            .strip_prefix(root)
            .unwrap_or(input)
            .with_extension("")
            .to_string_lossy()
            .to_ascii_lowercase();
        let log = Self {
            start: Instant::now(),
            stream,
            stats: BTreeMap::new(),
        };
        log.line(format_args!("BinaryAssetBuilder started"));
        Some(log)
    }

    pub(super) fn line(&self, message: fmt::Arguments<'_>) {
        stream_message(format_args!(
            "[{}] {message}\n",
            Clock(self.start.elapsed())
        ));
    }

    pub(super) fn loading(&self, path: &Path) {
        let path = path.to_string_lossy().to_lowercase();
        if let Some(unc) = path.strip_prefix(r"\\?\unc\") {
            self.line(format_args!(r"Loading 'file://\\{unc}'."));
        } else {
            let path = path.strip_prefix(r"\\?\").unwrap_or(&path);
            self.line(format_args!("Loading 'file://{path}'."));
        }
    }

    pub(super) fn phase(&self, label: &str) {
        self.line(format_args!("{label}: {}", self.stream));
    }

    pub(super) fn stream_event(&self, label: &str) {
        self.line(format_args!("{} {label}", self.stream));
    }

    pub(super) fn asset(&mut self, path: &Path, asset: &CompiledAsset, elapsed: Duration) {
        let Some((kind, name)) = asset.name.split_once(':') else {
            return;
        };
        let file = path
            .file_name()
            .unwrap_or(path.as_os_str())
            .to_string_lossy()
            .to_lowercase();
        self.line(format_args!(
            "{file}: Compiling {} [{:08x}:{:08x}]",
            asset.name, asset.id.type_id, asset.id.instance_id
        ));
        let stats = match self.stats.get_mut(kind) {
            Some(stats) => stats,
            None => self.stats.entry(kind.to_owned()).or_default(),
        };
        stats.count += 1;
        stats.total += elapsed;
        if stats.count == 1 || elapsed > stats.longest {
            stats.longest = elapsed;
            stats.slowest = name.to_owned();
        }
    }

    pub(super) fn complete(&self) {
        self.stream_event("Stream complete");
        self.line(format_args!("BinaryAssetBuilder complete"));
        let mut total = Duration::ZERO;
        for (kind, stats) in &self.stats {
            self.line(format_args!("{kind}:"));
            self.line(format_args!("      Instances Processed: {}", stats.count));
            self.line(format_args!(
                "      Total Processing Time: {}",
                Clock(stats.total)
            ));
            self.line(format_args!(
                "      Longest Processing Time: {} ({})",
                Clock(stats.longest),
                stats.slowest
            ));
            self.line(format_args!(
                "      Average Processing Time: {:.7} seconds",
                (stats.total / stats.count).as_secs_f64()
            ));
            total += stats.total;
        }
        self.line(format_args!(
            "Total Processing Time for All Types: {}",
            Clock(total)
        ));
    }
}

struct Clock(Duration);

impl Display for Clock {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let secs = self.0.as_secs();
        write!(
            formatter,
            "{:02}:{:02}:{:02}.{:07}",
            secs / 3600,
            (secs / 60) % 60,
            secs % 60,
            self.0.subsec_nanos() / 100
        )
    }
}
