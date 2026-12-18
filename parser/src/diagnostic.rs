//! The one diagnostic type that every stage of the toolchain reports with, and
//! its text renderer.
//!
//! Diagnostics are data: no stage prints. The CLI renders them as text, and
//! the web app reads the same fields to draw underlines and offer fixes.

use annotate_snippets::{Annotation, AnnotationKind, Group, Level, Patch, Renderer, Snippet};

use crate::sources::{SourceFile, Sources};
use crate::span::Span;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

/// A stable identifier such as `E0002`. Each code has a long-form explanation;
/// see [`Explanation`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Code(pub &'static str);

impl std::fmt::Display for Code {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

/// The long-form text behind a [`Code`], as shown by `rotenfels explain`.
#[derive(Clone, Copy, Debug)]
pub struct Explanation {
    pub code: Code,
    /// One line that says what the code is about.
    pub summary: &'static str,
    pub text: &'static str,
}

/// A piece of source with a remark attached.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Label {
    pub span: Span,
    /// May be empty: the span is then underlined without text.
    pub message: String,
}

/// A concrete change to the source that would fix the problem.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suggestion {
    pub message: String,
    pub edits: Vec<Edit>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edit {
    /// The text to replace. An empty span inserts.
    pub span: Span,
    pub replacement: String,
}

/// One error or warning, from any stage.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub severity: Severity,
    pub code: Code,
    pub message: String,
    /// Where the problem is.
    pub primary: Label,
    /// Other places that help to understand it.
    pub secondary: Vec<Label>,
    /// Why this is a problem.
    pub notes: Vec<String>,
    /// What to do about it, in words.
    pub help: Vec<String>,
    /// What to do about it, as edits.
    pub suggestions: Vec<Suggestion>,
}

impl Diagnostic {
    pub fn error(code: Code, message: impl Into<String>, span: Span) -> Self {
        Self::new(Severity::Error, code, message, span)
    }

    pub fn warning(code: Code, message: impl Into<String>, span: Span) -> Self {
        Self::new(Severity::Warning, code, message, span)
    }

    fn new(severity: Severity, code: Code, message: impl Into<String>, span: Span) -> Self {
        Self {
            severity,
            code,
            message: message.into(),
            primary: Label {
                span,
                message: String::new(),
            },
            secondary: Vec::new(),
            notes: Vec::new(),
            help: Vec::new(),
            suggestions: Vec::new(),
        }
    }

    /// Sets the text shown at the primary span.
    pub fn label(mut self, message: impl Into<String>) -> Self {
        self.primary.message = message.into();
        self
    }

    pub fn secondary(mut self, span: Span, message: impl Into<String>) -> Self {
        self.secondary.push(Label {
            span,
            message: message.into(),
        });
        self
    }

    pub fn note(mut self, note: impl Into<String>) -> Self {
        self.notes.push(note.into());
        self
    }

    pub fn help(mut self, help: impl Into<String>) -> Self {
        self.help.push(help.into());
        self
    }

    /// Suggests replacing `span` with `replacement`.
    pub fn suggest(
        mut self,
        message: impl Into<String>,
        span: Span,
        replacement: impl Into<String>,
    ) -> Self {
        self.suggestions.push(Suggestion {
            message: message.into(),
            edits: vec![Edit {
                span,
                replacement: replacement.into(),
            }],
        });
        self
    }

    /// Renders the diagnostic the way the Rust compiler would: a headline, the
    /// source lines with the spans underlined, then notes, help and fixes.
    pub fn render(&self, file: &str, source: &str, style: Style) -> String {
        self.render_in(&Sources::new(file, source), style)
    }

    /// Like [`Diagnostic::render`], for a program of several files: each
    /// file with a span in it is shown, the file of the primary span first.
    pub fn render_in(&self, sources: &Sources, style: Style) -> String {
        let level = match self.severity {
            Severity::Error => Level::ERROR,
            Severity::Warning => Level::WARNING,
        };

        let labels = std::iter::once((
            self.primary.span,
            AnnotationKind::Primary,
            self.primary.message.as_str(),
        ))
        .chain(
            self.secondary
                .iter()
                .map(|label| (label.span, AnnotationKind::Context, label.message.as_str())),
        )
        .collect();
        let mut main =
            Group::with_title(level.primary_title(self.message.as_str()).id(self.code.0));
        for snippet in snippets(sources, labels) {
            main = main.element(snippet);
        }
        for note in &self.notes {
            main = main.element(Level::NOTE.message(note.as_str()));
        }
        for help in &self.help {
            main = main.element(Level::HELP.message(help.as_str()));
        }

        let mut report: Vec<Group<'_>> = vec![main];
        for suggestion in &self.suggestions {
            let mut group =
                Group::with_title(Level::HELP.secondary_title(suggestion.message.as_str()));
            let file = |edit: &Edit| sources.file_at(edit.span.start);
            let mut files: Vec<&SourceFile> = Vec::new();
            for edit in &suggestion.edits {
                if !files.iter().any(|seen| seen.start == file(edit).start) {
                    files.push(file(edit));
                }
            }
            for shown in files {
                let mut patched = Snippet::source(sources.file_text(shown)).path(&*shown.name);
                for edit in &suggestion.edits {
                    if file(edit).start == shown.start {
                        let local = edit.span.start - shown.start..edit.span.end - shown.start;
                        patched = patched.patch(Patch::new(local, edit.replacement.as_str()));
                    }
                }
                group = group.element(patched);
            }
            report.push(group);
        }

        let renderer = match style {
            Style::Plain => Renderer::plain(),
            Style::Colored => Renderer::styled(),
        };
        renderer.render(&report)
    }
}

/// One snippet per file that a span is in, in the order of the spans. In a
/// snippet the spans count from the start of its file.
fn snippets<'a>(
    sources: &'a Sources,
    spans: Vec<(Span, AnnotationKind, &'a str)>,
) -> Vec<Snippet<'a, Annotation<'a>>> {
    let mut files: Vec<&SourceFile> = Vec::new();
    for (span, _, _) in &spans {
        let file = sources.file_at(span.start);
        if !files.iter().any(|seen| seen.start == file.start) {
            files.push(file);
        }
    }
    files
        .into_iter()
        .map(|file| {
            let mut snippet = Snippet::source(sources.file_text(file)).path(&*file.name);
            for &(span, kind, message) in &spans {
                if sources.file_at(span.start).start != file.start {
                    continue;
                }
                let local = span.start - file.start..span.end - file.start;
                let annotation = kind.span(local);
                snippet = snippet.annotation(if message.is_empty() {
                    annotation
                } else {
                    annotation.label(message)
                });
            }
            snippet
        })
        .collect()
}

/// How [`Diagnostic::render`] decorates its output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// Text only. Stable, so tests compare against it.
    Plain,
    /// With ANSI colour codes, for a terminal.
    Colored,
}
