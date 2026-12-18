//! Turns the syntax errors that the lexers and parsers of both grammars
//! report into diagnostics.
//!
//! M0 rewords ANTLR's own messages. lustre's error strategy, which records
//! facts and words them for a reader, replaces this in M1 (PLAN.md, M1).

use std::cell::RefCell;
use std::rc::Rc;

use antlr4rust::error_listener::ErrorListener;
use antlr4rust::errors::ANTLRError;
use antlr4rust::recognizer::Recognizer;
use antlr4rust::token::Token;
use antlr4rust::token_factory::TokenFactory;

use crate::{Diagnostic, Span, codes};

enum Raw {
    /// The lexer could not start a token here. One-based line, zero-based
    /// column in characters.
    Lexer { line: isize, column: isize },
    Parser {
        /// Inclusive byte range of the offending token.
        found: (isize, isize),
        message: String,
    },
}

/// Collects syntax errors from the lexer and the parser.
#[derive(Clone, Default)]
pub(crate) struct Collector(Rc<RefCell<Vec<Raw>>>);

pub(crate) struct Listener(Collector);

impl Collector {
    pub(crate) fn listener(&self) -> Listener {
        Listener(self.clone())
    }

    /// Words the collected errors, in the order they were found. `language`
    /// names what the text should be, as in "not part of any Esterel token".
    pub(crate) fn into_diagnostics(
        self,
        source: &str,
        base: usize,
        language: &str,
    ) -> Vec<Diagnostic> {
        let mut diagnostics = Vec::new();
        let mut last_unknown = None;
        for raw in self.0.borrow().iter() {
            match raw {
                Raw::Lexer { line, column } => {
                    let start = offset_of(source, *line, *column);
                    // A run of unknown characters is one mistake.
                    if last_unknown != Some(start) {
                        diagnostics.push(unknown_character(source, start, base, language));
                    }
                    let width = source[start..].chars().next().map_or(0, char::len_utf8);
                    last_unknown = Some(start + width);
                }
                Raw::Parser { found, message } => {
                    let span = span_from(source, base, found.0, found.1);
                    diagnostics.push(syntax_error(message, span, language));
                }
            }
        }
        diagnostics
    }
}

impl<'a, T: Recognizer<'a>> ErrorListener<'a, T> for Listener {
    fn syntax_error(
        &self,
        _recognizer: &T,
        offending_symbol: Option<&<T::TF as TokenFactory<'a>>::Inner>,
        line: isize,
        column: isize,
        msg: &str,
        _error: Option<&ANTLRError>,
    ) {
        let raw = match offending_symbol {
            // The parser always names the token it stumbled on.
            Some(token) => Raw::Parser {
                found: (token.get_start(), token.get_stop()),
                message: msg.to_owned(),
            },
            None => Raw::Lexer { line, column },
        };
        self.0.0.borrow_mut().push(raw);
    }
}

/// Rewords one of ANTLR's messages: names in backticks, and what was
/// expected before what was found.
fn syntax_error(message: &str, span: Span, language: &str) -> Diagnostic {
    let quoted = backticks(message);
    let (headline, label) = if let Some(rest) = quoted.strip_prefix("missing ") {
        match rest.split_once(" at ") {
            Some((missing, found)) => (
                format!("expected {missing}, found {found}"),
                format!("{missing} is missing before this"),
            ),
            None => (format!("expected {rest}"), String::new()),
        }
    } else if let Some(rest) = quoted
        .strip_prefix("mismatched input ")
        .or_else(|| quoted.strip_prefix("extraneous input "))
    {
        match rest.split_once(" expecting ") {
            Some((found, expected)) => (
                format!("expected {}, found {found}", one_of(expected)),
                "unexpected here".to_owned(),
            ),
            None => (format!("unexpected {rest}"), "unexpected here".to_owned()),
        }
    } else if let Some(rest) = quoted.strip_prefix("no viable alternative at input ") {
        (
            format!("cannot read {rest} as {language}"),
            "the error is here or just before".to_owned(),
        )
    } else {
        (quoted, String::new())
    };
    Diagnostic::error(codes::SYNTAX_ERROR, headline, span).label(label)
}

/// `{';', '||'}` → "one of `;`, `||`".
fn one_of(expected: &str) -> String {
    match expected.strip_prefix('{').and_then(|e| e.strip_suffix('}')) {
        Some(list) => format!("one of {list}"),
        None => expected.to_owned(),
    }
}

/// `'end'` → `` `end` ``, and `<EOF>` → "the end of the file".
fn backticks(message: &str) -> String {
    let mut out = String::new();
    let mut quoted = false;
    for c in message.chars() {
        if c == '\'' {
            out.push('`');
            quoted = !quoted;
        } else {
            out.push(c);
        }
    }
    let out = out
        .replace("`<EOF>`", "the end of the file")
        .replace("<EOF>", "the end of the file");
    // ANTLR names the token kinds by their grammar names.
    out.split_inclusive([' ', ',', '{', '}'])
        .map(|word| {
            let (name, rest) = word.split_at(word.trim_end_matches([' ', ',', '{', '}']).len());
            let name = match name {
                "ID" => "a name",
                "INT" => "an integer",
                "FLOAT" => "a float",
                "STRING" => "a string",
                // The operators of the kernel grammar.
                "PAR" => "`|`",
                "STAR" => "`*`",
                "SUSPEND" => "`⊃`",
                "ABORT" => "`≫`",
                "WEAK_ABORT" => "`>`",
                "AWAIT" => "`⇒`",
                "IMMEDIATE" => "`·`",
                "SHIFT" => "`↑`",
                other => other,
            };
            format!("{name}{rest}")
        })
        .collect()
}

fn unknown_character(source: &str, start: usize, base: usize, language: &str) -> Diagnostic {
    let Some(character) = source[start..].chars().next() else {
        return Diagnostic::error(
            codes::UNKNOWN_CHARACTER,
            "unexpected end of file",
            Span::new(base + start, base + start),
        );
    };
    let span = Span::new(base + start, base + start + character.len_utf8());
    if character == '"' {
        return Diagnostic::error(codes::UNKNOWN_CHARACTER, "unterminated string", span)
            .label("this string is not closed on its line");
    }
    Diagnostic::error(
        codes::UNKNOWN_CHARACTER,
        format!("unknown character `{character}`"),
        span,
    )
    .label(format!("not part of any {language} token"))
}

/// Byte offset of a one-based line and a zero-based column in characters.
fn offset_of(source: &str, line: isize, column: isize) -> usize {
    let line_start = source
        .split_inclusive('\n')
        .take(usize::try_from(line - 1).unwrap_or(0))
        .map(str::len)
        .sum::<usize>()
        .min(source.len());
    let in_line = source[line_start..]
        .char_indices()
        .nth(usize::try_from(column).unwrap_or(0))
        .map_or(source.len() - line_start, |(i, _)| i);
    line_start + in_line
}

/// Span of an inclusive ANTLR range of `source`, moved by `base`. A stop
/// before the start (the EOF token, or a rule that matched nothing) gives an
/// empty span. The end is moved to the next character boundary, so that a
/// token such as `⊃` is covered whole however its stop is counted.
pub(crate) fn span_from(source: &str, base: usize, start: isize, stop: isize) -> Span {
    let start = usize::try_from(start).unwrap_or(0).min(source.len());
    let mut end = usize::try_from(stop + 1)
        .unwrap_or(0)
        .clamp(start, source.len());
    while !source.is_char_boundary(end) {
        end += 1;
    }
    Span::new(base + start, base + end)
}
