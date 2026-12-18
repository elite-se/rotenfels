//! Esterel parser.
//!
//! The public API is [`parse`]: source text and a dialect in, our own AST and
//! syntax diagnostics out. No ANTLR type appears in it, so the parser
//! technology can be replaced without touching any other package.
//!
//! A second grammar reads terms of the kernel calculus, as `rotenfels kernel`
//! prints them: see [`kernel`] and [`parse_kernel`].

pub mod ast;
pub mod codes;
mod diagnostic;
mod errors;
pub mod kernel;
mod sources;
mod span;
mod v5;

/// Output of the ANTLR tool; see `scripts/generate.sh`. Never edit by hand.
#[allow(clippy::all, clippy::pedantic, unsafe_code, unused, nonstandard_style)]
mod generated {
    #[rustfmt::skip]
    pub mod esterelbaselistener;
    #[rustfmt::skip]
    pub mod esterellexer;
    #[rustfmt::skip]
    pub mod esterellistener;
    #[rustfmt::skip]
    pub mod esterelparser;
    #[rustfmt::skip]
    pub mod kernelbaselistener;
    #[rustfmt::skip]
    pub mod kernellexer;
    #[rustfmt::skip]
    pub mod kernellistener;
    #[rustfmt::skip]
    pub mod kernelparser;
}

pub use diagnostic::{Code, Diagnostic, Edit, Explanation, Label, Severity, Style, Suggestion};
pub use sources::{Location, SourceFile, Sources};
pub use span::Span;

/// A named variant of the Esterel language.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Dialect {
    /// Esterel v5, as in the v5.91 language primer.
    #[default]
    V5,
}

impl Dialect {
    pub const ALL: &[Dialect] = &[Dialect::V5];

    /// The name used on the command line and in messages.
    pub fn name(self) -> &'static str {
        match self {
            Dialect::V5 => "v5",
        }
    }

    /// One sentence for people choosing a dialect.
    pub fn description(self) -> &'static str {
        match self {
            Dialect::V5 => "Esterel v5, the language of the INRIA compiler v5.91 and its primer.",
        }
    }

    pub fn from_name(name: &str) -> Option<Dialect> {
        Self::ALL.iter().copied().find(|d| d.name() == name)
    }
}

/// The result of parsing one source file.
///
/// A program is always returned. After syntax errors it holds whatever could
/// be recovered, and `diagnostics` says what went wrong.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Parsed {
    pub program: ast::Program,
    pub diagnostics: Vec<Diagnostic>,
}

impl Parsed {
    pub fn has_errors(&self) -> bool {
        self.diagnostics
            .iter()
            .any(|d| d.severity == Severity::Error)
    }
}

/// Parses one source text. Spans count from its start.
pub fn parse(source: &str, dialect: Dialect) -> Parsed {
    match dialect {
        Dialect::V5 => v5::parse(source, 0),
    }
}

/// Parses file `file` of `sources`. Its spans index the text of all files.
pub fn parse_file(sources: &Sources, file: usize, dialect: Dialect) -> Parsed {
    let file = &sources.files()[file];
    match dialect {
        Dialect::V5 => v5::parse(sources.file_text(file), file.start),
    }
}

/// The result of parsing a kernel term.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedKernel {
    /// `None` only if nothing could be read at all.
    pub term: Option<kernel::Term>,
    pub diagnostics: Vec<Diagnostic>,
}

/// Parses a term of the kernel calculus, compact or not. Spans count from the
/// start of `source`.
pub fn parse_kernel(source: &str) -> ParsedKernel {
    kernel::parse(source, 0)
}

/// Parses file `file` of `sources` as a kernel term.
pub fn parse_kernel_file(sources: &Sources, file: usize) -> ParsedKernel {
    let file = &sources.files()[file];
    kernel::parse(sources.file_text(file), file.start)
}
