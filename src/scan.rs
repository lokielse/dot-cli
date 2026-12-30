//! Walks a directory tree in parallel and counts every recognised file.

use std::{
    ffi::OsStr,
    panic::{self, AssertUnwindSafe},
    path::{Path, PathBuf},
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
    },
    thread,
    time::{Duration, Instant},
};

use ignore::{DirEntry, WalkBuilder, WalkState};
use tokei::{Config, LanguageType};

use crate::model::{Counts, FileStat, Report};

/// Dependency and build directories that hold no code of the project itself.
/// Hidden directories (`.git`, `.venv`, ...) are skipped separately.
pub const EXCLUDED_DIRS: &[&str] = &[
    "node_modules",
    "bower_components",
    "jspm_packages",
    "vendor",
    "target",
    "dist",
    "build",
    "out",
    "obj",
    "__pycache__",
    "venv",
    "site-packages",
    "Pods",
    "Carthage",
    "DerivedData",
    "coverage",
];

#[derive(Debug)]
pub enum ScanEvent {
    File(FileStat),
    /// A file or directory could not be read.
    Skipped,
}

/// A scan running in the background. The channel disconnects when it is done.
pub struct Scan {
    pub events: Receiver<ScanEvent>,
    cancelled: Arc<AtomicBool>,
    elapsed: Arc<OnceLock<Duration>>,
}

impl Scan {
    /// How long the scan took. Known once `events` has disconnected.
    pub fn elapsed(&self) -> Option<Duration> {
        self.elapsed.get().copied()
    }

    /// Asks the walker threads to stop, without waiting for them.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
}

/// Scans `root` in the background. `all` turns every exclusion off.
pub fn start(root: PathBuf, all: bool) -> Scan {
    let (sender, events) = mpsc::channel();
    let cancelled = Arc::new(AtomicBool::new(false));
    let stop = Arc::clone(&cancelled);
    let elapsed = Arc::new(OnceLock::new());
    let finished = Arc::clone(&elapsed);
    let started = Instant::now();

    thread::spawn(move || {
        let walker = WalkBuilder::new(&root)
            .standard_filters(!all)
            .require_git(false)
            .follow_links(false)
            .threads(thread::available_parallelism().map_or(1, |n| n.get()))
            .filter_entry(move |entry| all || !is_excluded(entry))
            .build_parallel();

        walker.run(|| {
            let sender = sender.clone();
            let stop = &stop;
            let root = &root;
            let config = Config::default();
            Box::new(move |entry| {
                if stop.load(Ordering::Relaxed) {
                    return WalkState::Quit;
                }
                let event = match entry {
                    Ok(entry) => count(entry, root, &config),
                    Err(_) => Some(ScanEvent::Skipped),
                };
                match event.map(|event| sender.send(event)) {
                    Some(Err(_)) => WalkState::Quit,
                    _ => WalkState::Continue,
                }
            })
        });
        let _ = finished.set(started.elapsed());
        // Closing the channel tells the receiver that the scan is over.
        drop(sender);
    });

    Scan {
        events,
        cancelled,
        elapsed,
    }
}

/// Scans `root` and waits for the result.
pub fn run(root: PathBuf, all: bool) -> Report {
    let mut report = Report::default();
    for event in start(root, all).events {
        report.ingest(event);
    }
    report
}

fn is_excluded(entry: &DirEntry) -> bool {
    // The root is what the user asked for, whatever its name.
    entry.depth() > 0
        && entry.file_type().is_some_and(|kind| kind.is_dir())
        && EXCLUDED_DIRS
            .iter()
            .any(|name| entry.file_name() == OsStr::new(name))
}

fn count(entry: DirEntry, root: &Path, config: &Config) -> Option<ScanEvent> {
    if !entry.file_type()?.is_file() {
        return None;
    }
    let language = LanguageType::from_path(entry.path(), config)?;
    let path = relative(entry.path(), root);
    // One file that trips the parser must not end the scan.
    let parse = || language.parse(entry.into_path(), config);
    let Ok(Ok(parsed)) = panic::catch_unwind(AssertUnwindSafe(parse)) else {
        return Some(ScanEvent::Skipped);
    };
    // Code embedded in another language counts toward the file that holds it.
    let stats = parsed.stats.summarise();
    Some(ScanEvent::File(FileStat {
        language,
        path,
        counts: Counts {
            files: 1,
            code: stats.code as u64,
            comments: stats.comments as u64,
            blanks: stats.blanks as u64,
        },
    }))
}

fn relative(path: &Path, root: &Path) -> String {
    let inside = path.strip_prefix(root).unwrap_or(path);
    let shown = if inside.as_os_str().is_empty() {
        // The root itself is a file.
        path.file_name().map_or(path, Path::new)
    } else {
        inside
    };
    shown.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use std::{fs, path::Path};

    use tempfile::TempDir;
    use tokei::LanguageType;

    use super::*;
    use crate::model::Counts;

    const RUST: &str = "fn main() {}\n";

    fn write(root: &Path, path: &str, text: &str) {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn tree(files: &[&str]) -> TempDir {
        // The default prefix starts with a dot; a plain name avoids confusion.
        let dir = tempfile::Builder::new().prefix("tree").tempdir().unwrap();
        for file in files {
            write(dir.path(), file, RUST);
        }
        dir
    }

    fn paths(report: &Report) -> Vec<String> {
        let mut paths: Vec<_> = report
            .languages
            .values()
            .flat_map(|language| &language.files)
            .map(|file| file.path.replace('\\', "/"))
            .collect();
        paths.sort();
        paths
    }

    fn scan(root: &Path, all: bool) -> Report {
        run(root.to_path_buf(), all)
    }

    #[test]
    fn counts_code_comments_and_blanks() {
        let dir = tree(&[]);
        write(dir.path(), "a.rs", "// hi\n\nfn main() {}\n");
        let report = scan(dir.path(), false);
        let expected = Counts {
            files: 1,
            code: 1,
            comments: 1,
            blanks: 1,
        };
        assert_eq!(report.total, expected);
        assert_eq!(report.total.lines(), 3);
        assert_eq!(report.languages[&LanguageType::Rust].counts, expected);
        assert_eq!(paths(&report), ["a.rs"]);
    }

    #[test]
    fn embedded_code_belongs_to_the_file() {
        let dir = tree(&[]);
        let text = "# Title\n\n```rust\n// note\nfn main() {}\n```\n\nEnd\n";
        write(dir.path(), "a.md", text);
        let report = scan(dir.path(), false);
        assert_eq!(report.total.lines(), text.lines().count() as u64);
        assert_eq!(report.languages.len(), 1);
        assert_eq!(report.total.files, 1);
    }

    #[test]
    fn skips_excluded_and_hidden_dirs() {
        let dir = tree(&[
            "src/a.rs",
            "tests/a.rs",
            "docs/a.rs",
            "node_modules/a.rs",
            ".git/a.rs",
            ".local/a.rs",
            "sub/target/a.rs",
        ]);
        let report = scan(dir.path(), false);
        assert_eq!(paths(&report), ["docs/a.rs", "src/a.rs", "tests/a.rs"]);
    }

    #[test]
    fn excluded_names_only_match_directories() {
        let dir = tree(&["src/build.rs"]);
        write(dir.path(), "build", "#!/bin/sh\necho hi\n");
        let report = scan(dir.path(), false);
        assert_eq!(paths(&report), ["build", "src/build.rs"]);
    }

    #[test]
    fn respects_gitignore_without_a_git_repo() {
        let dir = tree(&["a.rs", "gen/a.rs"]);
        write(dir.path(), ".gitignore", "gen/\n");
        assert_eq!(paths(&scan(dir.path(), false)), ["a.rs"]);
    }

    #[test]
    fn all_disables_exclusions() {
        let dir = tree(&[
            "a.rs",
            "gen/a.rs",
            "node_modules/a.rs",
            ".local/a.rs",
            "target/a.rs",
        ]);
        write(dir.path(), ".gitignore", "gen/\n");
        let report = scan(dir.path(), true);
        assert_eq!(report.languages[&LanguageType::Rust].files.len(), 5);
    }

    #[test]
    fn named_root_is_always_scanned() {
        let dir = tree(&["target/a.rs", ".local/a.rs"]);
        write(dir.path(), ".gitignore", "/target\n.local\n");
        for name in ["target", ".local"] {
            let report = scan(&dir.path().join(name), false);
            assert_eq!(paths(&report), ["a.rs"], "{name}");
        }
    }

    #[test]
    fn a_single_file_can_be_scanned() {
        let dir = tree(&["a.rs"]);
        let report = scan(&dir.path().join("a.rs"), false);
        assert_eq!(paths(&report), ["a.rs"]);
    }

    #[test]
    fn elapsed_is_known_when_the_events_end() {
        let dir = tree(&["a.rs"]);
        let scan = start(dir.path().to_path_buf(), false);
        assert_eq!(scan.events.iter().count(), 1);
        assert!(scan.elapsed().is_some());
    }

    #[test]
    fn cancelled_scan_ends_early() {
        let names: Vec<_> = (0..2000).map(|i| format!("{i}.rs")).collect();
        let dir = tree(&names.iter().map(String::as_str).collect::<Vec<_>>());
        let scan = start(dir.path().to_path_buf(), false);
        scan.cancel();
        assert!(scan.events.iter().count() < 2000);
    }

    #[cfg(unix)]
    #[test]
    fn unreadable_file_is_skipped() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tree(&["a.rs", "b.rs"]);
        let locked = dir.path().join("b.rs");
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
        let report = scan(dir.path(), false);
        assert_eq!(paths(&report), ["a.rs"]);
        assert_eq!(report.skipped, 1);
    }
}
