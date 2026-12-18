//! The programs of `tests/corpus/`, which must be read without any problem.
//!
//! `lecture/` holds the examples of the lecture that guides what Rotenfels
//! shows (PLAN.md, section 1). Its files form one program, as
//! `peoplecounter.strl` runs modules of `conditioner.strl` and `counter.strl`.

use std::fs;
use std::path::{Path, PathBuf};

use rotenfels_core::{Options, Sources, Style, analyze_files};

fn files(dir: &str) -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/corpus")
        .join(dir);
    let mut files: Vec<PathBuf> = fs::read_dir(&dir)
        .expect("the corpus directory exists")
        .map(|entry| entry.expect("a readable directory entry").path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "strl")
        })
        .collect();
    files.sort();
    files
}

fn read(path: &Path) -> (String, String) {
    let name = path.file_name().unwrap().to_string_lossy().into_owned();
    (
        name,
        fs::read_to_string(path).expect("a readable source file"),
    )
}

#[test]
fn the_lecture_examples_form_one_program_without_problems() {
    let files = files("lecture");
    assert!(files.len() >= 10, "the lecture corpus is missing");
    let mut paths = files.iter();
    let (name, text) = read(paths.next().unwrap());
    let mut sources = Sources::new(name, text);
    for path in paths {
        let (name, text) = read(path);
        sources.add(name, &text);
    }

    let analysis = analyze_files(sources, &Options::default());
    let rendered: Vec<String> = analysis
        .diagnostics
        .iter()
        .map(|diagnostic| diagnostic.render_in(&analysis.sources, Style::Plain))
        .collect();
    assert!(rendered.is_empty(), "{}", rendered.join("\n"));

    for module in ["ABRO", "PEOPLECOUNTER", "VENDING", "P8", "HOST"] {
        assert!(analysis.module(module).is_some(), "module {module} missing");
    }
}
