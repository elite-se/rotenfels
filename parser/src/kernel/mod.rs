//! The syntax of kernel terms: the broadcasting calculus of the lecture, with
//! the abbreviations of its slide 359 (PLAN.md, section 4.3).
//!
//! This is syntax only, with spans. `rotenfels_core::kernel` turns it into
//! the terms that the semantics works on, expands the abbreviations, and
//! checks that every exit has a trap to leave.

mod lower;

use antlr4rust::InputStream;
use antlr4rust::common_token_stream::CommonTokenStream;
use antlr4rust::parser::Parser as _;

use crate::errors::Collector;
use crate::generated::kernellexer::KernelLexer;
use crate::generated::kernelparser::KernelParser;
use crate::{ParsedKernel, Span};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Term {
    pub kind: TermKind,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TermKind {
    /// A completion code: `0` (nothing), `1` (pause) or an exit `k ≥ 2`. The
    /// digits as written; `core` checks the value.
    Code(String),
    /// `!s`.
    Emit(Name),
    /// `s ? p, q`.
    Present {
        signal: Name,
        then: Box<Term>,
        otherwise: Box<Term>,
    },
    /// `s ⊃ p`, and the abbreviations `s ≫ p`, `s > p`, `s ⇒ p`, each also
    /// with a dot for `immediate`.
    Guarded {
        signal: Name,
        immediate: bool,
        operator: Operator,
        /// The operator with its dot.
        operator_span: Span,
        body: Box<Term>,
    },
    /// `↑p`.
    Shift(Box<Term>),
    /// `p \ s`.
    Local { body: Box<Term>, signal: Name },
    /// `p*`.
    Loop(Box<Term>),
    /// `{p}`.
    Trap(Box<Term>),
    /// `p; q; …`.
    Sequence(Vec<Term>),
    /// `p | q | …`.
    Parallel(Vec<Term>),
    /// What a syntax error left of a term.
    Error,
}

/// The operator between a signal and a term.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operator {
    /// `⊃` or `:>`: `suspend`. In the kernel without a dot; with a dot it is
    /// an abbreviation.
    Suspend,
    /// `≫` or `>>`: `abort`.
    Abort,
    /// `>`: `weak abort`.
    WeakAbort,
    /// `⇒` or `=>`: `await … do`.
    Await,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Name {
    pub name: String,
    pub span: Span,
}

pub(crate) fn parse(source: &str, base: usize) -> ParsedKernel {
    let collector = Collector::default();

    let mut lexer = KernelLexer::new(InputStream::new(source));
    lexer.remove_error_listeners();
    lexer.add_error_listener(Box::new(collector.listener()));

    let mut parser = KernelParser::new(CommonTokenStream::new(lexer));
    parser.remove_error_listeners();
    parser.add_error_listener(Box::new(collector.listener()));

    let tree = parser.kernel();
    let mut diagnostics = collector.into_diagnostics(source, base, "kernel");
    let term = tree
        .ok()
        .and_then(|tree| lower::kernel(&tree, source, base));
    if term.is_none() && diagnostics.is_empty() {
        diagnostics.push(crate::Diagnostic::error(
            crate::codes::SYNTAX_ERROR,
            "the parser gave up",
            Span::new(base, base),
        ));
    }
    diagnostics.sort_by_key(|diagnostic| diagnostic.primary.span.start);
    ParsedKernel { term, diagnostics }
}
