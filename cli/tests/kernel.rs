use std::process::{Command, Output};

fn rotenfels(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rotenfels"))
        .args(args)
        .output()
        .expect("the rotenfels binary runs")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn shows_both_levels() {
    let output = rotenfels(&["kernel", "--term", "S ≫ (!O; 1)"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        "\
compact  S ≫ (!O; 1)
kernel   {(↑(S ⊃ (!O; 1)); 2) | (1; {(S ? (↑2; 2), 1)*})}
"
    );
}

#[test]
fn shows_each_step_in_ascii() {
    let output = rotenfels(&["kernel", "--steps", "--ascii", "--term", "S >> !O"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        "\
compact  S >> !O
       →  S > (S :> !O)
       →  {(^(S :> !O); 2) | S => 2}
       →  {(^(S :> !O); 2) | (1; S .=> 2)}
kernel   {(^(S :> !O); 2) | (1; {(S ? (^2; 2), 1)*})}
"
    );
}

#[test]
fn the_kernel_level_rejects_abbreviations() {
    let output = rotenfels(&["kernel", "--level", "kernel", "--term", "S ⇒ !O"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).starts_with("error[E0401]"),
        "{}",
        stderr(&output)
    );
    assert!(output.stdout.is_empty());
}

#[test]
fn esterel_files_are_for_later() {
    let output = rotenfels(&["kernel", "abro.strl"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("milestone M2"));
}
