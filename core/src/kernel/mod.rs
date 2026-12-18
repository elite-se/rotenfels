//! The kernel language of pure Esterel, as terms of the broadcasting calculus,
//! in two levels (PLAN.md, section 4.3):
//!
//! - [`Term`], the **kernel**: what the term semantics (`must`, `can`,
//!   reactions) and the circuit translation work on.
//! - [`Compact`], the **compact kernel**: the kernel with the abbreviations of
//!   the lecture's slide 359 (`s ≫ p` for `abort`, `s ⇒ p` for `await`, …).
//!   Esterel expands to this first, so that each derived statement is still
//!   one recognisable term; [`Compact::expand`] then unfolds the
//!   abbreviations, one definition at a time (see [`compact`]).
//!
//! Both are the same type, [`Term<A>`], whose parameter says what a term may
//! contain beyond the kernel. For [`Term`] that is [`Pure`], which has no
//! values, so a backend that matches a kernel term handles
//! `Term::Abbreviation(pure) => match *pure {}` and nothing else extra.
//!
//! `Display` writes the notation of the calculus as the lecture does:
//! `1; !O1; (1; ((I1 ? !O2, 0) | (I3 ? 0, !O3)))*`. [`Term::ascii`] writes
//! the same with ASCII operators, which the kernel grammar reads too.
//!
//! Not yet here (M2): the link from each term to the statement it came from,
//! and the data part (variables, valued signals, host calls).

pub mod compact;
pub mod syntax;

use std::fmt;

pub use compact::{Abbreviation, AbbreviationKind, Compact};

/// A kernel statement, extended by `A`. `0` and `1` are the completion codes
/// of `nothing` and `pause`; an exit is a code `k ≥ 2`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Term<A = Pure> {
    /// `nothing`: terminates at once. Written `0`.
    Nothing,
    /// `pause`: waits for the next instant. Written `1`.
    Pause,
    /// `emit s`. Written `!s`.
    Emit(String),
    /// `present s then p else q end`. Written `s ? p, q`.
    Present {
        signal: String,
        then: Box<Term<A>>,
        otherwise: Box<Term<A>>,
    },
    /// `suspend p when s`. Written `s ⊃ p`.
    Suspend { signal: String, body: Box<Term<A>> },
    /// `p; q; …`. Written `p; q`.
    Sequence(Vec<Term<A>>),
    /// `p || q || …`. Written `p | q`.
    Parallel(Vec<Term<A>>),
    /// `loop p end`. Written `p*`.
    Loop(Box<Term<A>>),
    /// `trap t in p end`. Written `{p}`.
    Trap(Box<Term<A>>),
    /// `exit t`, as its completion code: `2` leaves the innermost trap, `k`
    /// leaves `k − 2` traps inside it as well, `k − 1` in all.
    Exit(u32),
    /// Puts a term under one more trap, so that its exits keep their target.
    /// Written `↑p`.
    Shift(Box<Term<A>>),
    /// `signal s in p end`. Written `p \ s`.
    Signal { signal: String, body: Box<Term<A>> },
    /// What the level adds to the kernel: nothing for [`Term`], the
    /// abbreviations for [`Compact`].
    Abbreviation(A),
}

/// The extension of the kernel itself: none. It has no values, so a
/// `Term<Pure>` holds no abbreviation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Pure {}

impl<A> Term<A> {
    /// `exit t` where `t` is the trap `depth` levels out: 0 is the innermost.
    pub fn exit(depth: u32) -> Self {
        Term::Exit(depth + 2)
    }

    fn boxed(self) -> Box<Self> {
        Box::new(self)
    }
}

impl<A: Notation> Term<A> {
    /// The term with ASCII operators: `:>` for `⊃`, `^` for `↑`, `>>` for `≫`,
    /// `=>` for `⇒` and `.` for `·`.
    pub fn ascii(&self) -> impl fmt::Display + '_ {
        Written {
            term: self,
            symbols: Symbols::Ascii,
        }
    }
}

impl Term {
    /// The same term at the compact level, which contains the kernel.
    pub fn to_compact(&self) -> Compact {
        self.map_extension(&|pure| match *pure {})
    }
}

impl<A> Term<A> {
    /// The same term with every extension replaced by `f` of it.
    fn map_extension<B>(&self, f: &impl Fn(&A) -> Term<B>) -> Term<B> {
        let map = |term: &Term<A>| term.map_extension(f).boxed();
        match self {
            Term::Nothing => Term::Nothing,
            Term::Pause => Term::Pause,
            Term::Emit(signal) => Term::Emit(signal.clone()),
            Term::Present {
                signal,
                then,
                otherwise,
            } => Term::Present {
                signal: signal.clone(),
                then: map(then),
                otherwise: map(otherwise),
            },
            Term::Suspend { signal, body } => Term::Suspend {
                signal: signal.clone(),
                body: map(body),
            },
            Term::Sequence(terms) => {
                Term::Sequence(terms.iter().map(|term| term.map_extension(f)).collect())
            }
            Term::Parallel(terms) => {
                Term::Parallel(terms.iter().map(|term| term.map_extension(f)).collect())
            }
            Term::Loop(body) => Term::Loop(map(body)),
            Term::Trap(body) => Term::Trap(map(body)),
            Term::Exit(code) => Term::Exit(*code),
            Term::Shift(body) => Term::Shift(map(body)),
            Term::Signal { signal, body } => Term::Signal {
                signal: signal.clone(),
                body: map(body),
            },
            Term::Abbreviation(extension) => f(extension),
        }
    }
}

// ---------------------------------------------------------------- notation

/// Which characters the operators are written with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Symbols {
    /// `⊃ ↑ ≫ ⇒ ·`, as in the lecture.
    Unicode,
    /// `:> ^ >> => .`, for terminals and keyboards.
    Ascii,
}

impl Symbols {
    fn suspend(self) -> &'static str {
        self.pick("⊃", ":>")
    }

    fn shift(self) -> &'static str {
        self.pick("↑", "^")
    }

    fn abort(self) -> &'static str {
        self.pick("≫", ">>")
    }

    fn weak_abort(self) -> &'static str {
        ">"
    }

    fn await_(self) -> &'static str {
        self.pick("⇒", "=>")
    }

    fn immediate(self) -> &'static str {
        self.pick("·", ".")
    }

    fn pick(self, unicode: &'static str, ascii: &'static str) -> &'static str {
        match self {
            Symbols::Unicode => unicode,
            Symbols::Ascii => ascii,
        }
    }
}

/// How an extension of the kernel is written. Implemented by [`Pure`] and
/// [`Abbreviation`].
pub trait Notation: Sized {
    /// How tightly it binds, on the scale of [`precedence`].
    fn precedence(&self) -> u8;
    fn write(&self, f: &mut fmt::Formatter<'_>, symbols: Symbols) -> fmt::Result;
}

impl Notation for Pure {
    fn precedence(&self) -> u8 {
        match *self {}
    }

    fn write(&self, _: &mut fmt::Formatter<'_>, _: Symbols) -> fmt::Result {
        match *self {}
    }
}

/// Levels of precedence, loosest first. An operand that binds looser than
/// its context is put in parentheses. The kernel grammar
/// (`parser/grammar/Kernel.g4`) has the same levels.
pub mod precedence {
    /// `s ? p, q`.
    pub const PRESENT: u8 = 0;
    /// `p | q`.
    pub const PARALLEL: u8 = 1;
    /// `p; q`.
    pub const SEQUENCE: u8 = 2;
    /// `s ⊃ p`, `↑p`, `p \ s` and the abbreviations: one operand, which is an
    /// atom.
    pub const PREFIX: u8 = 3;
    /// `0`, `!s`, `{p}`, `p*`.
    pub const ATOM: u8 = 4;
}

use precedence::{ATOM, PARALLEL, PREFIX, PRESENT, SEQUENCE};

impl<A: Notation> Term<A> {
    pub(crate) fn precedence(&self) -> u8 {
        match self {
            Term::Present { .. } => PRESENT,
            Term::Parallel(_) => PARALLEL,
            Term::Sequence(_) => SEQUENCE,
            Term::Suspend { .. } | Term::Signal { .. } | Term::Shift(_) => PREFIX,
            Term::Abbreviation(extension) => extension.precedence(),
            Term::Nothing
            | Term::Pause
            | Term::Emit(_)
            | Term::Loop(_)
            | Term::Trap(_)
            | Term::Exit(_) => ATOM,
        }
    }

    pub(crate) fn write(
        &self,
        f: &mut fmt::Formatter<'_>,
        context: u8,
        symbols: Symbols,
    ) -> fmt::Result {
        let parenthesize = self.precedence() < context;
        if parenthesize {
            f.write_str("(")?;
        }
        match self {
            Term::Nothing => f.write_str("0")?,
            Term::Pause => f.write_str("1")?,
            Term::Emit(signal) => write!(f, "!{signal}")?,
            Term::Exit(code) => write!(f, "{code}")?,
            Term::Present {
                signal,
                then,
                otherwise,
            } => {
                // Sequences in a branch are put in parentheses, as the
                // lecture does: `(s ? (↑p; 2), 1)`.
                write!(f, "{signal} ? ")?;
                then.write(f, PREFIX, symbols)?;
                f.write_str(", ")?;
                otherwise.write(f, PREFIX, symbols)?;
            }
            Term::Suspend { signal, body } => {
                write!(f, "{signal} {} ", symbols.suspend())?;
                body.write(f, ATOM, symbols)?;
            }
            Term::Sequence(terms) => write_list(f, terms, "; ", PREFIX, symbols)?,
            // Sequences in a parallel are put in parentheses, as the lecture
            // does: `{(↑p; 2) | s ·⇒ 2}`.
            Term::Parallel(terms) => write_list(f, terms, " | ", PREFIX, symbols)?,
            Term::Loop(body) => {
                body.write(f, ATOM, symbols)?;
                f.write_str("*")?;
            }
            Term::Trap(body) => {
                f.write_str("{")?;
                body.write(f, PRESENT, symbols)?;
                f.write_str("}")?;
            }
            Term::Shift(body) => {
                f.write_str(symbols.shift())?;
                body.write(f, ATOM, symbols)?;
            }
            Term::Signal { signal, body } => {
                body.write(f, ATOM, symbols)?;
                write!(f, " \\ {signal}")?;
            }
            Term::Abbreviation(extension) => extension.write(f, symbols)?,
        }
        if parenthesize {
            f.write_str(")")?;
        }
        Ok(())
    }
}

fn write_list<A: Notation>(
    f: &mut fmt::Formatter<'_>,
    terms: &[Term<A>],
    separator: &str,
    operand: u8,
    symbols: Symbols,
) -> fmt::Result {
    for (index, term) in terms.iter().enumerate() {
        if index > 0 {
            f.write_str(separator)?;
        }
        term.write(f, operand, symbols)?;
    }
    Ok(())
}

struct Written<'a, A> {
    term: &'a Term<A>,
    symbols: Symbols,
}

impl<A: Notation> fmt::Display for Written<'_, A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.term.write(f, PRESENT, self.symbols)
    }
}

impl<A: Notation> fmt::Display for Term<A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.write(f, PRESENT, Symbols::Unicode)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) fn emit<A>(signal: &str) -> Term<A> {
        Term::Emit(signal.to_owned())
    }

    pub(crate) fn present<A>(signal: &str, then: Term<A>, otherwise: Term<A>) -> Term<A> {
        Term::Present {
            signal: signal.to_owned(),
            then: Box::new(then),
            otherwise: Box::new(otherwise),
        }
    }

    /// The example of the lecture (slide 351):
    ///
    /// ```esterel
    /// pause;
    /// emit O1;
    /// loop
    ///   pause;
    ///   [ present I1 then emit O2 end present
    ///   || present I3 else emit O3 end present ]
    /// end loop
    /// ```
    #[test]
    fn the_lecture_example_is_written_as_the_lecture_writes_it() {
        let term: Term = Term::Sequence(vec![
            Term::Pause,
            emit("O1"),
            Term::Loop(Box::new(Term::Sequence(vec![
                Term::Pause,
                Term::Parallel(vec![
                    present("I1", emit("O2"), Term::Nothing),
                    present("I3", Term::Nothing, emit("O3")),
                ]),
            ]))),
        ]);
        assert_eq!(
            term.to_string(),
            "1; !O1; (1; ((I1 ? !O2, 0) | (I3 ? 0, !O3)))*"
        );
    }

    /// Slide 357: exits from two nested traps.
    #[test]
    fn exit_codes_count_the_traps_left() {
        let inner: Term = Term::Trap(Box::new(Term::Parallel(vec![
            Term::Nothing,
            Term::Pause,
            Term::exit(0),
            Term::exit(1),
        ])));
        let term = Term::Trap(Box::new(Term::Parallel(vec![inner, Term::exit(0)])));
        assert_eq!(term.to_string(), "{{0 | 1 | 2 | 3} | 2}");
    }

    #[test]
    fn prefix_operators_take_an_atom() {
        let body: Term = Term::Sequence(vec![emit("S"), present("S", emit("O"), Term::Pause)]);
        let local = Term::Signal {
            signal: "S".to_owned(),
            body: Box::new(body),
        };
        let suspended = Term::Suspend {
            signal: "T".to_owned(),
            body: Box::new(local.clone()),
        };
        assert_eq!(local.to_string(), "(!S; (S ? !O, 1)) \\ S");
        assert_eq!(
            Term::Sequence(vec![suspended, Term::Shift(Box::new(Term::exit(0)))]).to_string(),
            "T ⊃ ((!S; (S ? !O, 1)) \\ S); ↑2"
        );
        // A loop binds tighter than a shift: `↑p*` is `↑(p*)`.
        let shifted_loop: Term = Term::Shift(Box::new(Term::Loop(Box::new(Term::Pause))));
        let looped_shift: Term = Term::Loop(Box::new(Term::Shift(Box::new(Term::Pause))));
        assert_eq!(shifted_loop.to_string(), "↑1*");
        assert_eq!(looped_shift.to_string(), "(↑1)*");
    }

    #[test]
    fn ascii_spells_the_operators_out() {
        let term: Term = Term::Suspend {
            signal: "s".to_owned(),
            body: Box::new(Term::Shift(Box::new(Term::exit(0)))),
        };
        assert_eq!(term.ascii().to_string(), "s :> (^2)");
    }
}
