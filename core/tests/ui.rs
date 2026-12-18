//! Snapshot tests of rendered diagnostics, in the manner of rustc's UI tests.
//!
//! Each `tests/ui/NAME.strl` (an Esterel program) and `tests/ui/NAME.kernel`
//! (a kernel term) is checked, and what a user would see is compared with
//! `tests/ui/NAME.stderr`. A kernel file whose first line is
//! `% level: kernel` is read at the kernel level, others at the compact one.
//!
//! After an intended change, regenerate the snapshots and review the diff:
//!
//! ```sh
//! BLESS=1 cargo test -p rotenfels-core --test ui
//! ```

use std::fs;
use std::path::{Path, PathBuf};

use rotenfels_core::kernel::syntax::{self, Level};
use rotenfels_core::{Diagnostic, Options, Sources, Style, analyze, explanations};

fn ui_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/ui")
}

fn sources() -> Vec<PathBuf> {
    let mut sources: Vec<PathBuf> = fs::read_dir(ui_dir())
        .expect("the ui directory exists")
        .map(|entry| entry.expect("a readable directory entry").path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "strl" || extension == "kernel")
        })
        .collect();
    sources.sort();
    sources
}

fn render(path: &Path) -> String {
    let source = fs::read_to_string(path).expect("a readable source file");
    let file = path.file_name().unwrap().to_string_lossy();
    let (diagnostics, sources): (Vec<Diagnostic>, Sources) = if path
        .extension()
        .is_some_and(|extension| extension == "kernel")
    {
        let level = if source.starts_with("% level: kernel") {
            Level::Kernel
        } else {
            Level::Compact
        };
        let read = syntax::read(&file, &source, level);
        (read.diagnostics, read.sources)
    } else {
        let analysis = analyze(&file, &source, &Options::default());
        (analysis.diagnostics, analysis.sources)
    };
    let rendered: Vec<String> = diagnostics
        .iter()
        .map(|diagnostic| diagnostic.render_in(&sources, Style::Plain))
        .collect();
    // The renderer pads some lines; trailing spaces would only be noise in
    // the snapshots.
    let mut text = rendered
        .join("\n\n")
        .lines()
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("\n");
    text.push('\n');
    text
}

#[test]
fn diagnostics_match_their_snapshots() {
    let bless = std::env::var_os("BLESS").is_some();
    let mut failures = Vec::new();
    for source in sources() {
        let actual = render(&source);
        let snapshot = source.with_extension("stderr");
        if bless {
            fs::write(&snapshot, &actual).expect("a writable snapshot");
            continue;
        }
        let expected = fs::read_to_string(&snapshot).unwrap_or_default();
        if actual != expected {
            failures.push(format!(
                "{}:\n--- expected\n{expected}\n--- actual\n{actual}",
                source.display()
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "{}\n\nIf the change is intended: BLESS=1 cargo test -p rotenfels-core --test ui",
        failures.join("\n")
    );
}

/// Every code has a test whose file name starts with the code.
#[test]
fn every_code_has_a_ui_test() {
    let names: Vec<String> = sources()
        .iter()
        .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    let missing: Vec<&str> = explanations()
        .iter()
        .map(|explanation| explanation.code.0)
        .filter(|code| !names.iter().any(|name| name.starts_with(code)))
        .collect();
    assert!(missing.is_empty(), "codes without a ui test: {missing:?}");
}
