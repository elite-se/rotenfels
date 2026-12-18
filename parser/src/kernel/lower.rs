//! Lowers the ANTLR parse tree of a kernel term to [`super::Term`].
//!
//! After a syntax error, missing parts become [`TermKind::Error`]; the parser
//! has already reported them.

use std::rc::Rc;

use antlr4rust::parser_rule_context::ParserRuleContext;
use antlr4rust::token::Token;

use super::{Name, Operator, Term, TermKind};
use crate::Span;
use crate::errors::span_from;
use crate::generated::kernelparser::*;

pub(super) fn kernel(ctx: &KernelContextAll<'_>, source: &str, base: usize) -> Option<Term> {
    let lowerer = Lowerer { source, base };
    ctx.term().map(|term| lowerer.term(&term))
}

struct Lowerer<'s> {
    source: &'s str,
    base: usize,
}

impl Lowerer<'_> {
    fn span<'input, C: ParserRuleContext<'input>>(&self, ctx: &C) -> Span {
        span_from(
            self.source,
            self.base,
            ctx.start().get_start(),
            ctx.stop().get_stop(),
        )
    }

    fn name<T: Token<Data = str> + ?Sized>(&self, token: Option<&T>) -> Option<Name> {
        let token = token.filter(|token| token.get_token_index() >= 0)?;
        Some(Name {
            name: token.get_text().to_owned(),
            span: span_from(self.source, self.base, token.get_start(), token.get_stop()),
        })
    }

    fn error(span: Span) -> Term {
        Term {
            kind: TermKind::Error,
            span,
        }
    }

    fn term(&self, ctx: &TermContextAll<'_>) -> Term {
        let span = self.span(ctx);
        if let Some(present) = ctx.present() {
            return self.present(&present);
        }
        match ctx.parallel() {
            Some(parallel) => self.parallel(&parallel),
            None => Self::error(span),
        }
    }

    fn present(&self, ctx: &PresentContextAll<'_>) -> Term {
        let span = self.span(ctx);
        let Some(signal) = self.name(ctx.signal.as_deref()) else {
            return Self::error(span);
        };
        let branch = |branch: &Option<Rc<SequenceContextAll<'_>>>| {
            Box::new(match branch.as_deref() {
                Some(sequence) => self.sequence(sequence),
                None => Self::error(span),
            })
        };
        Term {
            kind: TermKind::Present {
                signal,
                then: branch(&ctx.then),
                otherwise: branch(&ctx.otherwise),
            },
            span,
        }
    }

    fn parallel(&self, ctx: &ParallelContextAll<'_>) -> Term {
        let span = self.span(ctx);
        let mut branches: Vec<Term> = ctx
            .sequence_all()
            .iter()
            .map(|sequence| self.sequence(sequence))
            .collect();
        match branches.len() {
            0 => Self::error(span),
            1 => branches.remove(0),
            _ => Term {
                kind: TermKind::Parallel(branches),
                span,
            },
        }
    }

    fn sequence(&self, ctx: &SequenceContextAll<'_>) -> Term {
        let span = self.span(ctx);
        let mut terms: Vec<Term> = ctx
            .prefix_all()
            .iter()
            .map(|prefix| self.prefix(prefix))
            .collect();
        match terms.len() {
            0 => Self::error(span),
            1 => terms.remove(0),
            _ => Term {
                kind: TermKind::Sequence(terms),
                span,
            },
        }
    }

    fn body(&self, ctx: &Option<Rc<PostfixContextAll<'_>>>, around: Span) -> Box<Term> {
        Box::new(match ctx.as_deref() {
            Some(postfix) => self.postfix(postfix),
            None => Self::error(around),
        })
    }

    fn prefix(&self, ctx: &PrefixContextAll<'_>) -> Term {
        let (kind, span) = match ctx {
            PrefixContextAll::GuardedContext(c) => {
                let span = self.span(c);
                let operator = c.op.as_deref().and_then(|op| {
                    let operator = match op.get_text() {
                        "⊃" | ":>" => Operator::Suspend,
                        "≫" | ">>" => Operator::Abort,
                        ">" => Operator::WeakAbort,
                        "⇒" | "=>" => Operator::Await,
                        _ => return None,
                    };
                    Some((
                        operator,
                        span_from(self.source, self.base, op.get_start(), op.get_stop()),
                    ))
                });
                let immediate = c
                    .immediate
                    .as_deref()
                    .map(|dot| span_from(self.source, self.base, dot.get_start(), dot.get_stop()));
                match (self.name(c.signal.as_deref()), operator) {
                    (Some(signal), Some((operator, op_span))) => (
                        TermKind::Guarded {
                            signal,
                            immediate: immediate.is_some(),
                            operator,
                            operator_span: immediate.map_or(op_span, |dot| dot.to(op_span)),
                            body: self.body(&c.body, span),
                        },
                        span,
                    ),
                    _ => (TermKind::Error, span),
                }
            }
            PrefixContextAll::ShiftContext(c) => {
                let span = self.span(c);
                (TermKind::Shift(self.body(&c.body, span)), span)
            }
            PrefixContextAll::LocalContext(c) => {
                let span = self.span(c);
                match self.name(c.signal.as_deref()) {
                    Some(signal) => (
                        TermKind::Local {
                            body: self.body(&c.body, span),
                            signal,
                        },
                        span,
                    ),
                    None => (TermKind::Error, span),
                }
            }
            PrefixContextAll::PlainContext(c) => {
                let span = self.span(c);
                return match c.postfix() {
                    Some(postfix) => self.postfix(&postfix),
                    None => Self::error(span),
                };
            }
            PrefixContextAll::Error(c) => (TermKind::Error, self.span(c)),
        };
        Term { kind, span }
    }

    /// `p**` is a loop of a loop of `p`; each star widens the span by one.
    fn postfix(&self, ctx: &PostfixContextAll<'_>) -> Term {
        let span = self.span(ctx);
        let mut term = match ctx.primary() {
            Some(primary) => self.primary(&primary),
            None => return Self::error(span),
        };
        for star in ctx.STAR_all() {
            let star = span_from(
                self.source,
                self.base,
                star.symbol.get_start(),
                star.symbol.get_stop(),
            );
            let span = term.span.to(star);
            term = Term {
                kind: TermKind::Loop(Box::new(term)),
                span,
            };
        }
        term
    }

    fn primary(&self, ctx: &PrimaryContextAll<'_>) -> Term {
        let (kind, span) = match ctx {
            PrimaryContextAll::ParenContext(c) => {
                // Parentheses only group; the term keeps their span.
                let span = self.span(c);
                let kind = c
                    .term()
                    .map_or(TermKind::Error, |term| self.term(&term).kind);
                (kind, span)
            }
            PrimaryContextAll::TrapContext(c) => {
                let span = self.span(c);
                let body = c
                    .term()
                    .map_or_else(|| Self::error(span), |term| self.term(&term));
                (TermKind::Trap(Box::new(body)), span)
            }
            PrimaryContextAll::CodeContext(c) => {
                let span = self.span(c);
                match self.name(c.code.as_deref()) {
                    Some(code) => (TermKind::Code(code.name), span),
                    None => (TermKind::Error, span),
                }
            }
            PrimaryContextAll::EmitContext(c) => {
                let span = self.span(c);
                match self.name(c.signal.as_deref()) {
                    Some(signal) => (TermKind::Emit(signal), span),
                    None => (TermKind::Error, span),
                }
            }
            PrimaryContextAll::Error(c) => (TermKind::Error, self.span(c)),
        };
        Term { kind, span }
    }
}
