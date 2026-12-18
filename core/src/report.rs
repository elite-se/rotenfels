//! Diagnostics as plain data, for other programs: the CLI's
//! JSON output and the web app. Enabled by the `report` feature.
//!
//! The library returns Rust types; this is a presentation of them. Every place
//! in the source is given in its file, three ways, because each reader counts
//! differently: UTF-8 byte offsets (Rust), UTF-16 offsets (JavaScript strings,
//! and so the editor), and a line and column for people.
//!
//! With the `typescript` feature, every type here also has a TypeScript
//! declaration; the wasm package's tests write them to its TypeScript.

use serde::Serialize;
#[cfg(feature = "typescript")]
use ts_rs::TS;

use crate::{Diagnostic, Severity, Sources, Span};

/// A place in one file of the program, counted three ways from the start of
/// the file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct Place {
    /// The file given, or a file that it includes.
    pub file: String,
    /// UTF-8 byte offset of the start.
    pub start: usize,
    /// UTF-8 byte offset of the end.
    pub end: usize,
    /// UTF-16 offset of the start: what JavaScript strings count.
    pub start_utf16: usize,
    /// UTF-16 offset of the end.
    pub end_utf16: usize,
    /// One-based.
    pub line: usize,
    /// One-based, in characters.
    pub column: usize,
}

impl Place {
    pub fn of(span: Span, sources: &Sources) -> Place {
        let file = sources.file_at(span.start);
        let text = sources.file_text(file);
        let (start, end) = (span.start - file.start, span.end - file.start);
        let utf16 = |offset: usize| text[..offset].encode_utf16().count();
        let location = sources.locate(span);
        Place {
            file: file.name.clone(),
            start,
            end,
            start_utf16: utf16(start),
            end_utf16: utf16(end),
            line: location.line,
            column: location.column,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(TS))]
#[serde(rename_all = "camelCase")]
pub enum SeverityReport {
    Error,
    Warning,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(TS))]
pub struct LabelReport {
    pub place: Place,
    /// May be empty.
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(TS))]
pub struct EditReport {
    /// The text to replace. An empty place inserts.
    pub place: Place,
    pub replacement: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(TS))]
pub struct FixReport {
    pub message: String,
    pub edits: Vec<EditReport>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typescript", derive(TS))]
pub struct DiagnosticReport {
    pub severity: SeverityReport,
    /// A stable code such as `E0201`.
    pub code: String,
    pub message: String,
    /// Where the problem is.
    pub primary: LabelReport,
    /// Other places that help to understand it.
    pub secondary: Vec<LabelReport>,
    pub notes: Vec<String>,
    pub help: Vec<String>,
    pub fixes: Vec<FixReport>,
    /// The diagnostic as `rotenfels check` prints it, without colours.
    pub rendered: String,
}

impl DiagnosticReport {
    pub fn of(diagnostic: &Diagnostic, sources: &Sources) -> Self {
        let label = |label: &crate::Label| LabelReport {
            place: Place::of(label.span, sources),
            message: label.message.clone(),
        };
        DiagnosticReport {
            severity: match diagnostic.severity {
                Severity::Error => SeverityReport::Error,
                Severity::Warning => SeverityReport::Warning,
            },
            code: diagnostic.code.0.to_owned(),
            message: diagnostic.message.clone(),
            primary: label(&diagnostic.primary),
            secondary: diagnostic.secondary.iter().map(label).collect(),
            notes: diagnostic.notes.clone(),
            help: diagnostic.help.clone(),
            fixes: diagnostic
                .suggestions
                .iter()
                .map(|suggestion| FixReport {
                    message: suggestion.message.clone(),
                    edits: suggestion
                        .edits
                        .iter()
                        .map(|edit| EditReport {
                            place: Place::of(edit.span, sources),
                            replacement: edit.replacement.clone(),
                        })
                        .collect(),
                })
                .collect(),
            rendered: diagnostic.render_in(sources, crate::Style::Plain),
        }
    }

    pub fn all(diagnostics: &[Diagnostic], sources: &Sources) -> Vec<Self> {
        diagnostics
            .iter()
            .map(|diagnostic| Self::of(diagnostic, sources))
            .collect()
    }
}
