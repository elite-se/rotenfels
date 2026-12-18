//! Writes the TypeScript declarations of everything that crosses into
//! JavaScript, generated from the Rust types:
//!
//! ```sh
//! cargo run -p rotenfels-wasm --features typescript --bin typescript -- ts/generated.ts
//! ```
//!
//! moon runs this as `wasm:types`; the file is not checked in.

use rotenfels_core::report::*;
use rotenfels_wasm::{CheckResult, KernelResult, KernelSettings, Settings};
use ts_rs::{Config, TS};

fn main() {
    let Some(path) = std::env::args().nth(1) else {
        eprintln!("usage: typescript OUTPUT.ts");
        std::process::exit(2);
    };
    let config = Config::new();
    // Each type comes after the ones it uses.
    let declarations = [
        Place::decl(&config),
        SeverityReport::decl(&config),
        LabelReport::decl(&config),
        EditReport::decl(&config),
        FixReport::decl(&config),
        DiagnosticReport::decl(&config),
        Settings::decl(&config),
        CheckResult::decl(&config),
        KernelSettings::decl(&config),
        KernelResult::decl(&config),
    ];
    let mut text = String::from(
        "// Generated from the Rust types by wasm/src/bin/typescript.rs. Do not edit.\n",
    );
    for declaration in declarations {
        text.push_str("\nexport ");
        text.push_str(declaration.trim());
        text.push('\n');
    }
    if let Err(error) = std::fs::write(&path, text) {
        eprintln!("error: cannot write {path}: {error}");
        std::process::exit(1);
    }
}
