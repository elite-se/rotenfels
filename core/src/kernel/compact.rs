//! The compact kernel: the kernel with the abbreviations of the lecture's
//! slide 359, and their expansion.
//!
//! Each abbreviation [unfolds](Abbreviation::unfold) into its definition on
//! the slide, which may use other abbreviations:
//!
//! | Statement | Abbreviation | Definition |
//! |---|---|---|
//! | `suspend p when immediate s` | `s ·⊃ p` | `{(s ? 1, 2)*}; s ⊃ p` |
//! | `await immediate s do p end` | `s ·⇒ p` | `{(s ? (↑p; 2), 1)*}` |
//! | `await s do p end` | `s ⇒ p` | `1; s ·⇒ p` |
//! | `weak abort p when immediate s` | `s ·> p` | `{(↑p; 2) \| s ·⇒ 2}` |
//! | `weak abort p when s` | `s > p` | `{(↑p; 2) \| s ⇒ 2}` |
//! | `abort p when immediate s` | `s ·≫ p` | `s ·> (s ·⊃ p)` |
//! | `abort p when s` | `s ≫ p` | `s > (s ⊃ p)` |
//!
//! [`Compact::unfold_once`] unfolds every abbreviation of a term by one
//! definition, so that the expansion can be shown step by step;
//! [`Compact::expand`] repeats it until only the kernel is left.

use std::fmt;

use super::precedence::{ATOM, PREFIX};
use super::{Notation, Symbols, Term};

/// A term of the compact kernel.
pub type Compact = Term<Abbreviation>;

/// `s ≫ p`, `s > p`, `s ⇒ p` and `s ·⊃ p`, each with or without the dot of
/// `immediate`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Abbreviation {
    pub kind: AbbreviationKind,
    /// Tests `signal` in the instant the statement starts, too.
    pub immediate: bool,
    pub signal: String,
    pub body: Box<Compact>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AbbreviationKind {
    /// `s ·⊃ p`. Without the dot, `s ⊃ p` is the kernel's own suspension and
    /// unfolds to [`Term::Suspend`].
    Suspend,
    /// `s ⇒ p`: `await s do p end`.
    Await,
    /// `s > p`: `weak abort p when s`.
    WeakAbort,
    /// `s ≫ p`: `abort p when s`.
    Abort,
}

impl Abbreviation {
    pub fn new(kind: AbbreviationKind, immediate: bool, signal: &str, body: Compact) -> Self {
        Abbreviation {
            kind,
            immediate,
            signal: signal.to_owned(),
            body: Box::new(body),
        }
    }

    /// The statement this abbreviates, as written in Esterel.
    pub fn statement(&self) -> String {
        let immediate = if self.immediate { "immediate " } else { "" };
        let signal = &self.signal;
        match self.kind {
            AbbreviationKind::Suspend => format!("suspend p when {immediate}{signal}"),
            AbbreviationKind::Await => format!("await {immediate}{signal} do p end"),
            AbbreviationKind::WeakAbort => format!("weak abort p when {immediate}{signal}"),
            AbbreviationKind::Abort => format!("abort p when {immediate}{signal}"),
        }
    }

    /// The definition of the abbreviation on slide 359, one step: the result
    /// may hold other abbreviations, but this one is gone.
    pub fn unfold(&self) -> Compact {
        let s = self.signal.as_str();
        let p = (*self.body).clone();
        let abbreviation =
            |kind, immediate, body| Term::Abbreviation(Abbreviation::new(kind, immediate, s, body));
        let exit: Compact = Term::exit(0);
        // `↑p; 2`: run `p` under one more trap, then leave that trap.
        let then_leave =
            |body: Compact| Term::Sequence(vec![Term::Shift(body.boxed()), exit.clone()]);
        match (self.kind, self.immediate) {
            // {(s ? 1, 2)*}; s ⊃ p
            (AbbreviationKind::Suspend, true) => Term::Sequence(vec![
                Term::Trap(
                    Term::Loop(
                        Term::Present {
                            signal: s.to_owned(),
                            then: Term::Pause.boxed(),
                            otherwise: exit.clone().boxed(),
                        }
                        .boxed(),
                    )
                    .boxed(),
                ),
                Term::Suspend {
                    signal: s.to_owned(),
                    body: p.boxed(),
                },
            ]),
            (AbbreviationKind::Suspend, false) => Term::Suspend {
                signal: s.to_owned(),
                body: p.boxed(),
            },
            // {(s ? (↑p; 2), 1)*}
            (AbbreviationKind::Await, true) => Term::Trap(
                Term::Loop(
                    Term::Present {
                        signal: s.to_owned(),
                        then: then_leave(p).boxed(),
                        otherwise: Term::Pause.boxed(),
                    }
                    .boxed(),
                )
                .boxed(),
            ),
            // 1; s ·⇒ p
            (AbbreviationKind::Await, false) => Term::Sequence(vec![
                Term::Pause,
                abbreviation(AbbreviationKind::Await, true, p),
            ]),
            // {(↑p; 2) | s ·⇒ 2} and {(↑p; 2) | s ⇒ 2}
            (AbbreviationKind::WeakAbort, immediate) => Term::Trap(
                Term::Parallel(vec![
                    then_leave(p),
                    abbreviation(AbbreviationKind::Await, immediate, exit),
                ])
                .boxed(),
            ),
            // s ·> (s ·⊃ p)
            (AbbreviationKind::Abort, true) => abbreviation(
                AbbreviationKind::WeakAbort,
                true,
                abbreviation(AbbreviationKind::Suspend, true, p),
            ),
            // s > (s ⊃ p)
            (AbbreviationKind::Abort, false) => abbreviation(
                AbbreviationKind::WeakAbort,
                false,
                Term::Suspend {
                    signal: s.to_owned(),
                    body: p.boxed(),
                },
            ),
        }
    }
}

impl Compact {
    /// Every abbreviation replaced by its definition, once. Abbreviations in
    /// the bodies are unfolded too; those that the definitions bring in are
    /// left for the next step.
    pub fn unfold_once(&self) -> Compact {
        self.map_extension(&|abbreviation: &Abbreviation| {
            let unfolded_body = abbreviation.body.unfold_once();
            Abbreviation {
                body: Box::new(unfolded_body),
                ..abbreviation.clone()
            }
            .unfold()
        })
    }

    /// The steps from this term to the kernel: this term, then each result of
    /// [`Compact::unfold_once`], the last of which is the kernel.
    pub fn expansion(&self) -> Vec<Compact> {
        let mut steps = vec![self.clone()];
        while let Some(last) = steps.last()
            && last.to_kernel().is_none()
        {
            let next = last.unfold_once();
            steps.push(next);
        }
        steps
    }

    /// The kernel term this abbreviates.
    pub fn expand(&self) -> Term {
        let mut term = self.clone();
        loop {
            if let Some(kernel) = term.to_kernel() {
                return kernel;
            }
            term = term.unfold_once();
        }
    }

    /// The same term in the kernel, if it holds no abbreviation.
    pub fn to_kernel(&self) -> Option<Term> {
        let all = |terms: &[Compact]| -> Option<Vec<Term>> {
            terms.iter().map(Compact::to_kernel).collect()
        };
        let boxed = |term: &Compact| term.to_kernel().map(Box::new);
        Some(match self {
            Term::Nothing => Term::Nothing,
            Term::Pause => Term::Pause,
            Term::Emit(signal) => Term::Emit(signal.clone()),
            Term::Present {
                signal,
                then,
                otherwise,
            } => Term::Present {
                signal: signal.clone(),
                then: boxed(then)?,
                otherwise: boxed(otherwise)?,
            },
            Term::Suspend { signal, body } => Term::Suspend {
                signal: signal.clone(),
                body: boxed(body)?,
            },
            Term::Sequence(terms) => Term::Sequence(all(terms)?),
            Term::Parallel(terms) => Term::Parallel(all(terms)?),
            Term::Loop(body) => Term::Loop(boxed(body)?),
            Term::Trap(body) => Term::Trap(boxed(body)?),
            Term::Exit(code) => Term::Exit(*code),
            Term::Shift(body) => Term::Shift(boxed(body)?),
            Term::Signal { signal, body } => Term::Signal {
                signal: signal.clone(),
                body: boxed(body)?,
            },
            Term::Abbreviation(_) => return None,
        })
    }
}

impl Notation for Abbreviation {
    fn precedence(&self) -> u8 {
        PREFIX
    }

    fn write(&self, f: &mut fmt::Formatter<'_>, symbols: Symbols) -> fmt::Result {
        let operator = match self.kind {
            AbbreviationKind::Suspend => symbols.suspend(),
            AbbreviationKind::Await => symbols.await_(),
            AbbreviationKind::WeakAbort => symbols.weak_abort(),
            AbbreviationKind::Abort => symbols.abort(),
        };
        let dot = if self.immediate {
            symbols.immediate()
        } else {
            ""
        };
        write!(f, "{} {dot}{operator} ", self.signal)?;
        self.body.write(f, ATOM, symbols)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kernel::tests::emit;

    fn abbreviation(kind: AbbreviationKind, immediate: bool, body: Compact) -> Compact {
        Term::Abbreviation(Abbreviation::new(kind, immediate, "s", body))
    }

    fn p() -> Compact {
        Term::Sequence(vec![emit("o"), Term::Pause])
    }

    /// Each definition of slide 359, one step, as the slide writes it.
    #[test]
    fn each_abbreviation_unfolds_to_its_definition_on_the_slide() {
        use AbbreviationKind::*;
        let cases = [
            (Suspend, true, "s ·⊃ (!o; 1)", "{(s ? 1, 2)*}; s ⊃ (!o; 1)"),
            (Await, true, "s ·⇒ (!o; 1)", "{(s ? (↑(!o; 1); 2), 1)*}"),
            (Await, false, "s ⇒ (!o; 1)", "1; s ·⇒ (!o; 1)"),
            (WeakAbort, true, "s ·> (!o; 1)", "{(↑(!o; 1); 2) | s ·⇒ 2}"),
            (WeakAbort, false, "s > (!o; 1)", "{(↑(!o; 1); 2) | s ⇒ 2}"),
            (Abort, true, "s ·≫ (!o; 1)", "s ·> (s ·⊃ (!o; 1))"),
            (Abort, false, "s ≫ (!o; 1)", "s > (s ⊃ (!o; 1))"),
        ];
        for (kind, immediate, written, definition) in cases {
            let term = abbreviation(kind, immediate, p());
            assert_eq!(term.to_string(), written);
            assert_eq!(term.unfold_once().to_string(), definition, "{written}");
        }
    }

    #[test]
    fn abort_expands_in_three_steps_to_the_kernel() {
        let term = abbreviation(AbbreviationKind::Abort, false, p());
        let steps: Vec<String> = term.expansion().iter().map(ToString::to_string).collect();
        assert_eq!(
            steps,
            [
                "s ≫ (!o; 1)",
                "s > (s ⊃ (!o; 1))",
                "{(↑(s ⊃ (!o; 1)); 2) | s ⇒ 2}",
                "{(↑(s ⊃ (!o; 1)); 2) | (1; s ·⇒ 2)}",
                "{(↑(s ⊃ (!o; 1)); 2) | (1; {(s ? (↑2; 2), 1)*})}",
            ]
        );
        assert_eq!(term.expand().to_string(), steps[4]);
    }

    #[test]
    fn a_kernel_term_is_its_own_expansion() {
        let term: Compact = Term::Loop(Box::new(p()));
        assert_eq!(term.expansion().len(), 1);
        assert_eq!(
            term.to_kernel().map(|kernel| kernel.to_compact()),
            Some(term)
        );
    }

    #[test]
    fn abbreviations_in_bodies_unfold_in_the_same_step() {
        let inner = abbreviation(AbbreviationKind::Await, true, emit("o"));
        let outer = abbreviation(AbbreviationKind::Suspend, false, inner);
        assert_eq!(outer.to_string(), "s ⊃ (s ·⇒ !o)");
        assert_eq!(outer.unfold_once().to_string(), "s ⊃ {(s ? (↑!o; 2), 1)*}");
    }
}
