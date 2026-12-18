use std::path::Path;
use std::process::{Command, Output};

fn rotenfels(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rotenfels"))
        .args(args)
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data"))
        .output()
        .expect("the rotenfels binary runs")
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn check_accepts_a_valid_file() {
    let output = rotenfels(&["check", "abro.strl"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(output.stderr.is_empty());
}

#[test]
fn check_reads_a_program_of_several_files() {
    let alone = rotenfels(&["check", "peoplecounter.strl"]);
    assert_eq!(alone.status.code(), Some(1));
    assert!(stderr(&alone).contains("no module named `CONDITIONER`"));

    let together = rotenfels(&[
        "check",
        "peoplecounter.strl",
        "conditioner.strl",
        "counter.strl",
    ]);
    assert_eq!(together.status.code(), Some(0), "{}", stderr(&together));
}

#[test]
fn check_renders_a_syntax_error_without_colour_when_piped() {
    let output = rotenfels(&["check", "broken.strl"]);
    assert_eq!(output.status.code(), Some(1));
    let text = stderr(&output);
    assert!(text.starts_with("error[E0002]: "), "{text}");
    assert!(text.contains(" --> broken.strl:6:22"), "{text}");
    assert!(!text.contains('\u{1b}'), "colour codes in piped output");
}

#[test]
fn check_writes_json() {
    let output = rotenfels(&["check", "--format", "json", "peoplecounter.strl"]);
    assert_eq!(output.status.code(), Some(1));
    let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    let diagnostic = &report["diagnostics"][0];
    assert_eq!(diagnostic["code"], "E0102");
    assert_eq!(diagnostic["primary"]["place"]["line"], 8);
}

#[test]
fn explain_lists_and_explains_codes() {
    let list = rotenfels(&["explain"]);
    assert_eq!(list.status.code(), Some(0));
    assert!(stdout(&list).contains("E0103  a module that runs itself"));

    let one = rotenfels(&["explain", "e0101"]);
    assert_eq!(one.status.code(), Some(0));
    assert!(stdout(&one).starts_with("E0101: two modules with the same name"));

    let unknown = rotenfels(&["explain", "E9999"]);
    assert_eq!(unknown.status.code(), Some(2));
}
