//! Reads kernel terms from text in the notation that [`Term`]'s `Display`
//! writes, Unicode or ASCII (grammar: `parser/grammar/Kernel.g4`).
//!
//! One grammar reads both levels. At [`Level::Kernel`], an abbreviation is
//! an error whose fix is its expansion; at [`Level::Compact`] it is a term
//! like any other. Either way, every exit must have a trap to leave.

use rotenfels_parser::kernel::{self as syntax, Operator, TermKind};

use super::{Abbreviation, AbbreviationKind, Compact, Term};
use crate::{Diagnostic, Severity, Sources, Span, codes};

/// Which terms the text may contain.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Level {
    /// The kernel only.
    Kernel,
    /// The kernel and the abbreviations of slide 359.
    #[default]
    Compact,
}

/// A kernel term read from text, and every problem found in it.
#[derive(Clone, Debug)]
pub struct KernelText {
    pub sources: Sources,
    /// `None` if there are errors.
    pub term: Option<Compact>,
    pub diagnostics: Vec<Diagnostic>,
}

impl KernelText {
    pub fn has_errors(&self) -> bool {
        self.diagnostics
            .iter()
            .any(|diagnostic| diagnostic.severity == Severity::Error)
    }
}

/// Reads one term from `text`, named `name` in messages.
pub fn read(name: &str, text: &str, level: Level) -> KernelText {
    let sources = Sources::new(name, text);
    let parsed = rotenfels_parser::parse_kernel_file(&sources, 0);
    let mut diagnostics = parsed.diagnostics;
    let syntax_ok = diagnostics.is_empty();

    let term = parsed.term.filter(|_| syntax_ok).and_then(|term| {
        let mut reader = Reader {
            level,
            diagnostics: &mut diagnostics,
        };
        let term = reader.term(&term, Traps::default());
        term.filter(|_| reader.diagnostics.is_empty())
    });

    diagnostics.sort_by_key(|diagnostic| diagnostic.primary.span.start);
    KernelText {
        sources,
        term,
        diagnostics,
    }
}

/// The traps around a term, as its exits see them.
#[derive(Clone, Copy, Debug, Default)]
struct Traps {
    /// How many traps surround the term.
    around: u32,
    /// How many `↑` surround it. Each adds one to the codes inside it, so an
    /// exit needs one more trap for each.
    shifts: u32,
}

impl Traps {
    /// The traps that an exit `code` needs around it.
    fn needed(self, code: u32) -> u64 {
        u64::from(code) - 1 + u64::from(self.shifts)
    }
}

struct Reader<'a> {
    level: Level,
    diagnostics: &'a mut Vec<Diagnostic>,
}

impl Reader<'_> {
    /// `None` after an error inside the term.
    fn term(&mut self, term: &syntax::Term, traps: Traps) -> Option<Compact> {
        let boxed = |term: Compact| Box::new(term);
        Some(match &term.kind {
            TermKind::Code(digits) => self.code(digits, term.span, traps)?,
            TermKind::Emit(signal) => Term::Emit(signal.name.clone()),
            TermKind::Present {
                signal,
                then,
                otherwise,
            } => {
                let then = self.term(then, traps);
                let otherwise = self.term(otherwise, traps);
                Term::Present {
                    signal: signal.name.clone(),
                    then: boxed(then?),
                    otherwise: boxed(otherwise?),
                }
            }
            TermKind::Guarded {
                signal,
                immediate,
                operator,
                operator_span,
                body,
            } => {
                // The bodies of the abbreviations stay at the same depth:
                // their definitions add a trap and shift the body under it.
                let body = self.term(body, traps)?;
                let kind = match operator {
                    Operator::Suspend if !immediate => {
                        return Some(Term::Suspend {
                            signal: signal.name.clone(),
                            body: boxed(body),
                        });
                    }
                    Operator::Suspend => AbbreviationKind::Suspend,
                    Operator::Abort => AbbreviationKind::Abort,
                    Operator::WeakAbort => AbbreviationKind::WeakAbort,
                    Operator::Await => AbbreviationKind::Await,
                };
                let abbreviation = Abbreviation::new(kind, *immediate, &signal.name, body);
                if self.level == Level::Kernel {
                    self.diagnostics
                        .push(not_in_kernel(&abbreviation, *operator_span, term.span));
                    return None;
                }
                Term::Abbreviation(abbreviation)
            }
            TermKind::Shift(body) => {
                let inside = Traps {
                    shifts: traps.shifts + 1,
                    ..traps
                };
                Term::Shift(boxed(self.term(body, inside)?))
            }
            TermKind::Local { body, signal } => Term::Signal {
                signal: signal.name.clone(),
                body: boxed(self.term(body, traps)?),
            },
            TermKind::Loop(body) => Term::Loop(boxed(self.term(body, traps)?)),
            TermKind::Trap(body) => {
                let inside = Traps {
                    around: traps.around + 1,
                    ..traps
                };
                Term::Trap(boxed(self.term(body, inside)?))
            }
            TermKind::Sequence(terms) => Term::Sequence(self.all(terms, traps)?),
            TermKind::Parallel(terms) => Term::Parallel(self.all(terms, traps)?),
            // The parser has reported it.
            TermKind::Error => return None,
        })
    }

    /// Reads every term, so that each error is reported.
    fn all(&mut self, terms: &[syntax::Term], traps: Traps) -> Option<Vec<Compact>> {
        let read: Vec<Option<Compact>> = terms.iter().map(|term| self.term(term, traps)).collect();
        read.into_iter().collect()
    }

    fn code(&mut self, digits: &str, span: Span, traps: Traps) -> Option<Compact> {
        match digits.parse::<u32>() {
            Ok(0) => Some(Term::Nothing),
            Ok(1) => Some(Term::Pause),
            Ok(code) if traps.needed(code) <= u64::from(traps.around) => Some(Term::Exit(code)),
            parsed => {
                self.diagnostics
                    .push(exit_without_trap(digits, parsed.ok(), span, traps));
                None
            }
        }
    }
}

fn not_in_kernel(abbreviation: &Abbreviation, operator: Span, term: Span) -> Diagnostic {
    let written = Term::<Abbreviation>::Abbreviation(abbreviation.clone());
    let expansion = written.expand();
    let mut replacement = expansion.to_string();
    // The term stood where an abbreviation may stand; its expansion may bind
    // looser, so it keeps its own parentheses.
    if expansion.precedence() < super::precedence::ATOM {
        replacement = format!("({replacement})");
    }
    Diagnostic::error(
        codes::ABBREVIATION_IN_KERNEL,
        format!(
            "`{written}` is an abbreviation, not a kernel term",
            written = OperatorOnly(abbreviation)
        ),
        operator,
    )
    .label(format!("abbreviates `{}`", abbreviation.statement()))
    .note(format!(
        "it unfolds one definition at a time:\n    {}",
        written
            .expansion()
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n  → ")
    ))
    .suggest("write its expansion in the kernel", term, replacement)
}

/// `s ≫ …`: an abbreviation without its body, for headlines.
struct OperatorOnly<'a>(&'a Abbreviation);

impl std::fmt::Display for OperatorOnly<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let shown = Abbreviation {
            body: Box::new(Term::Nothing),
            ..self.0.clone()
        };
        let text = Term::<Abbreviation>::Abbreviation(shown).to_string();
        // Replace the placeholder body `0` by an ellipsis.
        write!(f, "{}…", text.trim_end_matches('0'))
    }
}

fn exit_without_trap(digits: &str, code: Option<u32>, span: Span, traps: Traps) -> Diagnostic {
    let around = match traps.around {
        0 => "no trap surrounds it".to_owned(),
        1 => "only 1 trap surrounds it".to_owned(),
        n => format!("only {n} traps surround it"),
    };
    let traps_word = |n: u64| {
        if n == 1 {
            "1 trap".to_owned()
        } else {
            format!("{n} traps")
        }
    };
    let diagnostic = match code {
        Some(code) if traps.shifts == 0 => Diagnostic::error(
            codes::EXIT_WITHOUT_TRAP,
            format!("the exit `{code}` has no trap to leave"),
            span,
        )
        .label(format!(
            "leaves {}, but {around}",
            traps_word(traps.needed(code))
        )),
        Some(code) => Diagnostic::error(
            codes::EXIT_WITHOUT_TRAP,
            format!("the exit `{code}` has no trap to leave"),
            span,
        )
        .label(format!(
            "needs {}: {} for its code and 1 for each `↑` around it; {around}",
            traps_word(traps.needed(code)),
            code - 1,
        ))
        .note("`↑p` adds one to every exit code in `p`, so that `p` can go under one more trap"),
        None => Diagnostic::error(
            codes::EXIT_WITHOUT_TRAP,
            format!("the exit `{digits}` is too large"),
            span,
        )
        .label(format!("no term has this many traps; {around}")),
    };
    diagnostic
        .note(
            "an exit `k ≥ 2` leaves `k − 1` traps: `2` the innermost, `3` the one around it too, …",
        )
        .help("put the term in a trap, `{…}`, or exit fewer traps")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn compact(text: &str) -> Compact {
        let read = read("t", text, Level::Compact);
        assert!(read.diagnostics.is_empty(), "{:?}", read.diagnostics);
        read.term.unwrap()
    }

    #[test]
    fn printing_and_reading_agree() {
        for text in [
            "1; !O1; (1; ((I1 ? !O2, 0) | (I3 ? 0, !O3)))*",
            "{{0 | 1 | 2 | 3} | 2}",
            "T ⊃ ((!S; (S ? !O, 1)) \\ S); {{↑2}}",
            "{(↑(s ⊃ (!o; 1)); 2) | (1; {(s ? (↑2; 2), 1)*})}",
            "s ·≫ (!o; 1)",
            "s > (s ·⊃ !o); t ⇒ {↑1*; 2}",
            "↑1*; (↑1)*",
        ] {
            assert_eq!(compact(text).to_string(), text);
        }
    }

    #[test]
    fn ascii_reads_as_unicode() {
        assert_eq!(
            compact("s .>> (!o; 1) | t :> {{^2}} | u => 1").to_string(),
            "s ·≫ (!o; 1) | t ⊃ {{↑2}} | u ⇒ 1"
        );
        let term = compact("s ·> {{↑2*}}");
        assert_eq!(compact(&term.ascii().to_string()), term);
    }

    #[test]
    fn sequences_in_parallels_and_branches_need_no_parentheses_to_be_read() {
        assert_eq!(compact("!a; 1 | !b").to_string(), "(!a; 1) | !b");
        assert_eq!(compact("s ? !a; 1, 0").to_string(), "s ? (!a; 1), 0");
    }

    #[test]
    fn at_the_kernel_level_an_abbreviation_is_an_error_with_its_expansion() {
        let read = read("t", "s ⇒ !o", Level::Kernel);
        assert!(read.term.is_none());
        let [diagnostic] = read.diagnostics.as_slice() else {
            panic!("one diagnostic expected: {:?}", read.diagnostics);
        };
        assert_eq!(diagnostic.code, codes::ABBREVIATION_IN_KERNEL);
        assert_eq!(
            diagnostic.suggestions[0].edits[0].replacement,
            "(1; {(s ? (↑!o; 2), 1)*})"
        );
    }

    #[test]
    fn exits_need_traps_and_shifts_count() {
        assert!(read("t", "{2}", Level::Kernel).diagnostics.is_empty());
        assert!(read("t", "{{3}}", Level::Kernel).diagnostics.is_empty());
        for text in ["2", "{3}", "{↑2}", "99999999999"] {
            let read = read("t", text, Level::Kernel);
            assert_eq!(read.diagnostics.len(), 1, "{text}");
            assert_eq!(read.diagnostics[0].code, codes::EXIT_WITHOUT_TRAP, "{text}");
        }
        // An abbreviation's body stays at the depth of the abbreviation.
        assert!(read("t", "{s ⇒ 2}", Level::Compact).diagnostics.is_empty());
    }
}
