//! The JavaScript-facing API of the toolchain.
//!
//! Every function takes and returns JSON text, which the TypeScript wrapper in
//! `ts/` parses. The shapes are those of `rotenfels_core::report` and of the
//! types below; `src/bin/typescript.rs` writes their TypeScript declarations.

use rotenfels_core::kernel::syntax::{self, Level};
use rotenfels_core::report::DiagnosticReport;
use rotenfels_core::{Dialect, Options, Sources};
use serde::{Deserialize, Serialize};
#[cfg(feature = "typescript")]
use ts_rs::TS;
use wasm_bindgen::prelude::*;

/// The name of the program when the settings give none.
const FILE: &str = "input.strl";

/// How to read the program.
#[derive(Default, Deserialize)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[serde(default)]
pub struct Settings {
    /// Default: `v5`.
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub dialect: Option<String>,
    /// The program's name, used in messages. Default: `input.strl`.
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub name: Option<String>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "typescript", derive(TS))]
pub struct CheckResult {
    pub diagnostics: Vec<DiagnosticReport>,
    /// The names of the modules that could be read.
    pub modules: Vec<String>,
}

/// Checks a program. `settings` is the JSON of [`Settings`]; the result is
/// the JSON of [`CheckResult`].
#[wasm_bindgen]
pub fn check(source: &str, settings: &str) -> Result<String, JsError> {
    let settings: Settings = serde_json::from_str(settings)?;
    let dialect = match settings.dialect.as_deref() {
        None => Dialect::default(),
        Some(name) => Dialect::from_name(name)
            .ok_or_else(|| JsError::new(&format!("unknown dialect `{name}`")))?,
    };
    let name = settings.name.as_deref().unwrap_or(FILE);
    let analysis = rotenfels_core::analyze_files(Sources::new(name, source), &Options { dialect });
    let result = CheckResult {
        diagnostics: DiagnosticReport::all(&analysis.diagnostics, &analysis.sources),
        modules: analysis
            .modules
            .iter()
            .map(|module| module.name.name.clone())
            .collect(),
    };
    Ok(serde_json::to_string(&result)?)
}

/// How to read and write a kernel term.
#[derive(Default, Deserialize)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[serde(default)]
pub struct KernelSettings {
    /// `"compact"` (default) allows the abbreviations; `"kernel"` does not.
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub level: Option<String>,
    /// Write the operators in ASCII. Default: Unicode, as in the lecture.
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub ascii: Option<bool>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "typescript", derive(TS))]
pub struct KernelResult {
    pub diagnostics: Vec<DiagnosticReport>,
    /// The term as read, then each step of its expansion; the last is the
    /// kernel. Empty if the term has errors.
    pub steps: Vec<String>,
}

/// Reads a kernel term and expands it. `settings` is the JSON of
/// [`KernelSettings`]; the result is the JSON of [`KernelResult`].
#[wasm_bindgen]
pub fn kernel(source: &str, settings: &str) -> Result<String, JsError> {
    let settings: KernelSettings = serde_json::from_str(settings)?;
    let level = match settings.level.as_deref() {
        None | Some("compact") => Level::Compact,
        Some("kernel") => Level::Kernel,
        Some(other) => return Err(JsError::new(&format!("unknown level `{other}`"))),
    };
    let ascii = settings.ascii.unwrap_or(false);
    let read = syntax::read("term", source, level);
    let steps = read
        .term
        .map(|term| {
            term.expansion()
                .iter()
                .map(|step| {
                    if ascii {
                        step.ascii().to_string()
                    } else {
                        step.to_string()
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    let result = KernelResult {
        diagnostics: DiagnosticReport::all(&read.diagnostics, &read.sources),
        steps,
    };
    Ok(serde_json::to_string(&result)?)
}
