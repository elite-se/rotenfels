//! Lowers the ANTLR parse tree to the AST.
//!
//! The tree can be incomplete after a syntax error. Lowering then keeps what
//! it can: a missing statement becomes [`ast::StatementKind::Error`], a
//! missing expression [`ast::ExprKind::Error`], and a declaration without a
//! name is left out. The parser has already reported the error.

use std::rc::Rc;

use antlr4rust::parser_rule_context::ParserRuleContext;
use antlr4rust::token::Token;
use antlr4rust::tree::TerminalNode;

use crate::errors::span_from;
use crate::generated::esterelparser::*;
use crate::generated::esterelparser::{
    Esterel_FLOAT as TOKEN_FLOAT, Esterel_ID as TOKEN_ID, Esterel_INT as TOKEN_INT,
    Esterel_STRING as TOKEN_STRING,
};
use crate::{Span, ast};

pub(super) fn program(ctx: &ProgramContextAll<'_>, source: &str, base: usize) -> ast::Program {
    let lowerer = Lowerer { source, base };
    ast::Program {
        modules: ctx
            .module_all()
            .iter()
            .filter_map(|module| lowerer.module(module))
            .collect(),
    }
}

type Terminal<'input> = TerminalNode<'input, EsterelParserContextType>;
type StatementCtx<'input> = Option<Rc<StatementContextAll<'input>>>;
type ExprCtx<'input> = Option<Rc<ExprContextAll<'input>>>;

/// Spans of the parse tree count from the start of the file; `base` moves
/// them to the program's joined text.
struct Lowerer<'s> {
    source: &'s str,
    base: usize,
}

impl Lowerer<'_> {
    // ------------------------------------------------------------- spans

    fn span<'input, C: ParserRuleContext<'input>>(&self, ctx: &C) -> Span {
        span_from(
            self.source,
            self.base,
            ctx.start().get_start(),
            ctx.stop().get_stop(),
        )
    }

    fn token_span<T: Token + ?Sized>(&self, token: &T) -> Span {
        span_from(self.source, self.base, token.get_start(), token.get_stop())
    }

    /// `None` for a token the parser made up while recovering from an error.
    fn ident<T: Token<Data = str> + ?Sized>(&self, token: &T) -> Option<ast::Ident> {
        (token.get_token_index() >= 0).then(|| ast::Ident {
            name: token.get_text().to_owned(),
            span: self.token_span(token),
        })
    }

    fn label<T: Token<Data = str> + ?Sized>(&self, token: Option<&T>) -> Option<ast::Ident> {
        token.and_then(|token| self.ident(token))
    }

    /// The identifiers among `terminals`. The generated `ID_all()` accessors
    /// can return other terminals too, so the token type is checked here.
    fn idents(&self, terminals: &[Rc<Terminal<'_>>]) -> Vec<ast::Ident> {
        terminals
            .iter()
            .filter(|terminal| terminal.symbol.get_token_type() == TOKEN_ID)
            .filter_map(|terminal| self.ident(&*terminal.symbol))
            .collect()
    }

    /// The text of a rule that matches one token, such as `combineFn`.
    fn single_token<'input, C: ParserRuleContext<'input>>(&self, ctx: &C) -> Option<ast::Ident> {
        (ctx.start().get_token_index() >= 0).then(|| ast::Ident {
            name: ctx.get_text(),
            span: self.span(ctx),
        })
    }

    // ----------------------------------------------------------- modules

    fn module(&self, ctx: &ModuleContextAll<'_>) -> Option<ast::Module> {
        let name = self.label(ctx.name.as_deref())?;
        let mut declarations = Vec::new();
        for declaration in ctx.declaration_all() {
            declarations.extend(self.declaration(&declaration));
        }
        Some(ast::Module {
            name,
            declarations,
            body: ctx.body.as_deref().map(|body| self.statement(body)),
            span: self.span(ctx),
        })
    }

    fn declaration(&self, ctx: &DeclarationContextAll<'_>) -> Option<ast::Declaration> {
        use ast::Declaration;

        Some(match ctx {
            DeclarationContextAll::InterfaceContext(interface) => {
                let direction = match interface.direction.as_deref()?.get_text() {
                    "input" => ast::Direction::Input,
                    "output" => ast::Direction::Output,
                    "inputoutput" => ast::Direction::InputOutput,
                    "return" => ast::Direction::Return,
                    _ => return None,
                };
                Declaration::Interface(ast::Interface {
                    direction,
                    signals: self.signal_decls(&interface.signalDecl_all()),
                    span: self.span(interface),
                })
            }
            DeclarationContextAll::SensorsContext(sensors) => Declaration::Sensors(
                sensors
                    .sensorDecl_all()
                    .iter()
                    .filter_map(|sensor| {
                        Some(ast::Sensor {
                            name: self.label(sensor.name.as_deref())?,
                            ty: self.label(sensor.ty.as_deref())?,
                        })
                    })
                    .collect(),
            ),
            DeclarationContextAll::RelationsContext(relations) => {
                Declaration::Relations(self.relations(relations))
            }
            DeclarationContextAll::TypesContext(types) => {
                Declaration::Types(self.idents(&types.ID_all()))
            }
            DeclarationContextAll::ConstantsContext(constants) => Declaration::Constants(
                constants
                    .constantDecl_all()
                    .iter()
                    .filter_map(|constant| {
                        let ty = self.label(constant.ty.as_deref())?;
                        let names = self
                            .idents(&constant.ID_all())
                            .into_iter()
                            .filter(|name| name.span != ty.span)
                            .collect();
                        Some(ast::Constant {
                            names,
                            value: constant.value.as_deref().map(|value| self.expr(value)),
                            ty,
                            span: self.span(&**constant),
                        })
                    })
                    .collect(),
            ),
            DeclarationContextAll::FunctionsContext(functions) => Declaration::Functions(
                functions
                    .functionDecl_all()
                    .iter()
                    .filter_map(|function| {
                        let name = self.label(function.name.as_deref())?;
                        let result = self.label(function.result.as_deref())?;
                        let parameters = self
                            .idents(&function.ID_all())
                            .into_iter()
                            .filter(|ty| ty.span != name.span && ty.span != result.span)
                            .collect();
                        Some(ast::Function {
                            name,
                            parameters,
                            result,
                            span: self.span(&**function),
                        })
                    })
                    .collect(),
            ),
            DeclarationContextAll::ProceduresContext(procedures) => {
                Declaration::Procedures(self.procedures(&procedures.procedureDecl_all()))
            }
            DeclarationContextAll::TasksContext(tasks) => {
                Declaration::Tasks(self.procedures(&tasks.procedureDecl_all()))
            }
            DeclarationContextAll::Error(_) => return None,
        })
    }

    fn relations(&self, ctx: &RelationsContext<'_>) -> Vec<ast::Relation> {
        ctx.relationItem_all()
            .iter()
            .filter_map(|item| match &**item {
                RelationItemContextAll::ExclusionContext(exclusion) => {
                    Some(ast::Relation::Exclusion {
                        signals: self.idents(&exclusion.ID_all()),
                        span: self.span(exclusion),
                    })
                }
                RelationItemContextAll::ImplicationContext(implication) => {
                    let mut names = self.idents(&implication.ID_all()).into_iter();
                    Some(ast::Relation::Implication {
                        from: names.next()?,
                        to: names.next()?,
                        operator: self.label(implication.op.as_deref())?,
                        span: self.span(implication),
                    })
                }
                RelationItemContextAll::Error(_) => None,
            })
            .collect()
    }

    fn procedures(&self, ctx: &[Rc<ProcedureDeclContextAll<'_>>]) -> Vec<ast::Procedure> {
        ctx.iter()
            .filter_map(|procedure| {
                let types = |list: &Option<Rc<TypeListContextAll<'_>>>| {
                    list.as_deref()
                        .map(|list| self.idents(&list.ID_all()))
                        .unwrap_or_default()
                };
                Some(ast::Procedure {
                    name: self.label(procedure.name.as_deref())?,
                    references: types(&procedure.refs),
                    values: types(&procedure.values),
                    span: self.span(&**procedure),
                })
            })
            .collect()
    }

    fn signal_decls(&self, ctx: &[Rc<SignalDeclContextAll<'_>>]) -> Vec<ast::SignalDecl> {
        ctx.iter()
            .filter_map(|decl| {
                let ty = decl.signalType().and_then(|ty| {
                    Some(ast::SignalType {
                        ty: self.label(ty.ty.as_deref())?,
                        combine: ty
                            .combineFn()
                            .and_then(|combine| self.single_token(&*combine)),
                    })
                });
                Some(ast::SignalDecl {
                    name: self.label(decl.name.as_deref())?,
                    init: decl.init.as_deref().map(|init| self.expr(init)),
                    ty,
                    span: self.span(&**decl),
                })
            })
            .collect()
    }

    // -------------------------------------------------------- statements

    fn statement(&self, ctx: &StatementContextAll<'_>) -> ast::Statement {
        let span = self.span(ctx);
        let mut branches: Vec<ast::Statement> = ctx
            .sequence_all()
            .iter()
            .map(|sequence| self.sequence(sequence))
            .collect();
        match branches.len() {
            0 => error(span),
            1 => branches.remove(0),
            _ => ast::Statement {
                kind: ast::StatementKind::Parallel(branches),
                span,
            },
        }
    }

    fn sequence(&self, ctx: &SequenceContextAll<'_>) -> ast::Statement {
        let span = self.span(ctx);
        let mut atoms: Vec<ast::Statement> =
            ctx.atom_all().iter().map(|atom| self.atom(atom)).collect();
        match atoms.len() {
            0 => error(span),
            1 => atoms.remove(0),
            _ => ast::Statement {
                kind: ast::StatementKind::Sequence(atoms),
                span,
            },
        }
    }

    /// A statement the grammar requires. Missing after a syntax error.
    fn required(&self, ctx: &StatementCtx<'_>, around: Span) -> Box<ast::Statement> {
        Box::new(match ctx.as_deref() {
            Some(statement) => self.statement(statement),
            None => error(around),
        })
    }

    fn optional(&self, ctx: &StatementCtx<'_>) -> Option<Box<ast::Statement>> {
        ctx.as_deref()
            .map(|statement| Box::new(self.statement(statement)))
    }

    fn atom(&self, ctx: &AtomContextAll<'_>) -> ast::Statement {
        use ast::StatementKind as S;

        let (kind, span) = match ctx {
            AtomContextAll::NothingContext(c) => (S::Nothing, self.span(c)),
            AtomContextAll::PauseContext(c) => (S::Pause, self.span(c)),
            AtomContextAll::HaltContext(c) => (S::Halt, self.span(c)),
            AtomContextAll::EmitContext(c) => {
                let span = self.span(c);
                match self.label(c.signal.as_deref()) {
                    Some(signal) => (
                        S::Emit {
                            signal,
                            value: c.value.as_deref().map(|value| self.expr(value)),
                        },
                        span,
                    ),
                    None => (S::Error, span),
                }
            }
            AtomContextAll::SustainContext(c) => {
                let span = self.span(c);
                match self.label(c.signal.as_deref()) {
                    Some(signal) => (
                        S::Sustain {
                            signal,
                            value: c.value.as_deref().map(|value| self.expr(value)),
                        },
                        span,
                    ),
                    None => (S::Error, span),
                }
            }
            AtomContextAll::PresentContext(c) => {
                let span = self.span(c);
                match c.presentBody() {
                    Some(body) => (self.present(&body, span), span),
                    None => (S::Error, span),
                }
            }
            AtomContextAll::IfContext(c) => {
                let span = self.span(c);
                let mut branches = vec![ast::Case {
                    test: self.expr_or_error(&c.expr(), span),
                    body: self.optional(&c.then),
                    span,
                }];
                for elsif in c.elsifPart_all() {
                    let elsif_span = self.span(&*elsif);
                    branches.push(ast::Case {
                        test: self.expr_or_error(&elsif.expr(), elsif_span),
                        body: self.optional(&elsif.statement()),
                        span: elsif_span,
                    });
                }
                (
                    S::If {
                        branches,
                        otherwise: self.optional(&c.otherwise),
                    },
                    span,
                )
            }
            AtomContextAll::LoopContext(c) => {
                let span = self.span(c);
                (S::Loop(self.required(&c.body, span)), span)
            }
            AtomContextAll::LoopEachContext(c) => {
                let span = self.span(c);
                (
                    S::LoopEach {
                        body: self.required(&c.body, span),
                        delay: self.delay_or_error(&c.delay(), span),
                    },
                    span,
                )
            }
            AtomContextAll::RepeatContext(c) => {
                let span = self.span(c);
                (
                    S::Repeat {
                        count: self.expr_or_error(&c.count, span),
                        body: self.required(&c.body, span),
                    },
                    span,
                )
            }
            AtomContextAll::AbortContext(c) => {
                let span = self.span(c);
                (
                    S::Abort {
                        weak: false,
                        body: self.required(&c.body, span),
                        cases: self.abort_cases(c.abortHandlers().as_deref(), span),
                    },
                    span,
                )
            }
            AtomContextAll::WeakAbortContext(c) => {
                let span = self.span(c);
                (
                    S::Abort {
                        weak: true,
                        body: self.required(&c.body, span),
                        cases: self.abort_cases(c.abortHandlers().as_deref(), span),
                    },
                    span,
                )
            }
            AtomContextAll::AwaitContext(c) => {
                let span = self.span(c);
                (
                    S::Await(self.await_cases(c.awaitBody().as_deref(), span)),
                    span,
                )
            }
            AtomContextAll::EveryContext(c) => {
                let span = self.span(c);
                (
                    S::Every {
                        delay: self.delay_or_error(&c.delay(), span),
                        body: self.required(&c.body, span),
                    },
                    span,
                )
            }
            AtomContextAll::SuspendContext(c) => {
                let span = self.span(c);
                (
                    S::Suspend {
                        body: self.required(&c.body, span),
                        delay: self.delay_or_error(&c.delay(), span),
                    },
                    span,
                )
            }
            AtomContextAll::TrapContext(c) => {
                let span = self.span(c);
                let traps = c
                    .trapDecl_all()
                    .iter()
                    .filter_map(|trap| {
                        Some(ast::TrapDecl {
                            name: self.label(trap.name.as_deref())?,
                            ty: self.label(trap.ty.as_deref()),
                        })
                    })
                    .collect();
                let handlers = c
                    .handler_all()
                    .iter()
                    .filter_map(|handler| {
                        let handler_span = self.span(&**handler);
                        Some(ast::Handler {
                            trap: self.label(handler.trap.as_deref())?,
                            body: *self.required(&handler.body, handler_span),
                            span: handler_span,
                        })
                    })
                    .collect();
                (
                    S::Trap {
                        traps,
                        body: self.required(&c.body, span),
                        handlers,
                    },
                    span,
                )
            }
            AtomContextAll::ExitContext(c) => {
                let span = self.span(c);
                match self.label(c.trap.as_deref()) {
                    Some(trap) => (
                        S::Exit {
                            trap,
                            value: c.value.as_deref().map(|value| self.expr(value)),
                        },
                        span,
                    ),
                    None => (S::Error, span),
                }
            }
            AtomContextAll::LocalSignalContext(c) => {
                let span = self.span(c);
                (
                    S::Signal {
                        signals: self.signal_decls(&c.signalDecl_all()),
                        body: self.required(&c.body, span),
                    },
                    span,
                )
            }
            AtomContextAll::VarContext(c) => {
                let span = self.span(c);
                let mut variables = Vec::new();
                for group in c.varGroup_all() {
                    let Some(ty) = self.label(group.ty.as_deref()) else {
                        continue;
                    };
                    for item in group.varItem_all() {
                        if let Some(name) = self.label(item.name.as_deref()) {
                            variables.push(ast::VarDecl {
                                name,
                                init: item.init.as_deref().map(|init| self.expr(init)),
                                ty: ty.clone(),
                            });
                        }
                    }
                }
                (
                    S::Var {
                        variables,
                        body: self.required(&c.body, span),
                    },
                    span,
                )
            }
            AtomContextAll::AssignContext(c) => {
                let span = self.span(c);
                match self.label(c.target.as_deref()) {
                    Some(variable) => (
                        S::Assign {
                            variable,
                            value: self.expr_or_error(&c.value, span),
                        },
                        span,
                    ),
                    None => (S::Error, span),
                }
            }
            AtomContextAll::CallContext(c) => {
                let span = self.span(c);
                match self.label(c.procedure.as_deref()) {
                    Some(procedure) => {
                        let references = self
                            .idents(&c.ID_all())
                            .into_iter()
                            .filter(|name| name.span != procedure.span)
                            .collect();
                        let values = c.expr_all().iter().map(|e| self.expr(e)).collect();
                        (
                            S::Call {
                                procedure,
                                references,
                                values,
                            },
                            span,
                        )
                    }
                    None => (S::Error, span),
                }
            }
            AtomContextAll::RunContext(c) => {
                let span = self.span(c);
                (self.run(c).unwrap_or(S::Error), span)
            }
            AtomContextAll::BlockContext(c) => {
                // `[p]` only groups; the statement keeps the brackets' span.
                let span = self.span(c);
                (self.required(&c.statement(), span).kind, span)
            }
            AtomContextAll::Error(c) => (S::Error, self.span(c)),
        };
        ast::Statement { kind, span }
    }

    fn present(&self, ctx: &PresentBodyContextAll<'_>, span: Span) -> ast::StatementKind {
        match ctx {
            PresentBodyContextAll::PresentThenContext(c) => ast::StatementKind::Present {
                cases: vec![ast::Case {
                    test: self.sig_test_or_error(&c.test, span),
                    body: self.optional(&c.then),
                    span: self.span(c),
                }],
                otherwise: self.optional(&c.otherwise),
            },
            PresentBodyContextAll::PresentCasesContext(c) => ast::StatementKind::Present {
                cases: c
                    .presentCase_all()
                    .iter()
                    .map(|case| {
                        let case_span = self.span(&**case);
                        ast::Case {
                            test: self.sig_test_or_error(&case.test, case_span),
                            body: self.optional(&case.body),
                            span: case_span,
                        }
                    })
                    .collect(),
                otherwise: self.optional(&c.otherwise),
            },
            PresentBodyContextAll::Error(_) => ast::StatementKind::Error,
        }
    }

    fn abort_cases(
        &self,
        ctx: Option<&AbortHandlersContextAll<'_>>,
        span: Span,
    ) -> Vec<ast::Case<ast::Delay>> {
        match ctx {
            Some(AbortHandlersContextAll::AbortSingleContext(c)) => vec![ast::Case {
                test: self.delay_or_error(&c.delay(), span),
                body: self.optional(&c.recovery),
                span: self.span(c),
            }],
            Some(AbortHandlersContextAll::AbortCasesContext(c)) => c
                .abortCase_all()
                .iter()
                .map(|case| {
                    let case_span = self.span(&**case);
                    ast::Case {
                        test: self.delay_or_error(&case.delay(), case_span),
                        body: self.optional(&case.body),
                        span: case_span,
                    }
                })
                .collect(),
            Some(AbortHandlersContextAll::Error(_)) | None => Vec::new(),
        }
    }

    fn await_cases(
        &self,
        ctx: Option<&AwaitBodyContextAll<'_>>,
        span: Span,
    ) -> Vec<ast::Case<ast::Delay>> {
        match ctx {
            Some(AwaitBodyContextAll::AwaitSingleContext(c)) => vec![ast::Case {
                test: self.delay_or_error(&c.delay(), span),
                body: self.optional(&c.body),
                span: self.span(c),
            }],
            Some(AwaitBodyContextAll::AwaitCasesContext(c)) => c
                .awaitCase_all()
                .iter()
                .map(|case| {
                    let case_span = self.span(&**case);
                    ast::Case {
                        test: self.delay_or_error(&case.delay(), case_span),
                        body: self.optional(&case.body),
                        span: case_span,
                    }
                })
                .collect(),
            Some(AwaitBodyContextAll::Error(_)) | None => Vec::new(),
        }
    }

    fn run(&self, ctx: &RunContext<'_>) -> Option<ast::StatementKind> {
        let target = ctx.runTarget()?;
        let first = self.label(target.name.as_deref())?;
        // `run NEW / M`: the module is the second name.
        let (module, alias) = match self.label(target.module_.as_deref()) {
            Some(module) => (module, Some(first)),
            None => (first, None),
        };
        let mut renamings = Vec::new();
        for renaming in ctx.renaming_all() {
            let kind = match renaming.kind.as_deref().map(|kind| kind.get_text()) {
                Some("signal") => ast::RenamingKind::Signal,
                Some("constant") => ast::RenamingKind::Constant,
                Some("type") => ast::RenamingKind::Type,
                Some("function") => ast::RenamingKind::Function,
                Some("procedure") => ast::RenamingKind::Procedure,
                Some("task") => ast::RenamingKind::Task,
                _ => continue,
            };
            for item in renaming.renameItem_all() {
                let actual = item
                    .actual
                    .as_deref()
                    .and_then(|actual| self.single_token(actual));
                if let (Some(actual), Some(formal)) = (actual, self.label(item.formal.as_deref())) {
                    renamings.push(ast::Renaming {
                        kind,
                        actual,
                        formal,
                    });
                }
            }
        }
        Some(ast::StatementKind::Run {
            module,
            alias,
            renamings,
        })
    }

    // ------------------------------------------------------ signal tests

    fn delay_or_error(&self, ctx: &Option<Rc<DelayContextAll<'_>>>, around: Span) -> ast::Delay {
        let missing = || ast::Delay {
            immediate: false,
            count: None,
            signal: signal_error(around),
            span: around,
        };
        let Some(ctx) = ctx.as_deref() else {
            return missing();
        };
        match ctx {
            DelayContextAll::ImmediateDelayContext(c) => ast::Delay {
                immediate: true,
                count: None,
                signal: self.sig_test_or_error(&c.sigTest(), self.span(c)),
                span: self.span(c),
            },
            DelayContextAll::PlainDelayContext(c) => ast::Delay {
                immediate: false,
                count: None,
                signal: self.sig_test_or_error(&c.sigTest(), self.span(c)),
                span: self.span(c),
            },
            DelayContextAll::CountDelayContext(c) => ast::Delay {
                immediate: false,
                count: c.count.as_deref().map(|count| self.expr(count)),
                signal: self.sig_test_or_error(&c.sigTest(), self.span(c)),
                span: self.span(c),
            },
            DelayContextAll::Error(_) => missing(),
        }
    }

    fn sig_test_or_error(
        &self,
        ctx: &Option<Rc<SigTestContextAll<'_>>>,
        around: Span,
    ) -> ast::SignalExpr {
        use ast::SignalExprKind as K;

        let Some(ctx) = ctx.as_deref() else {
            return signal_error(around);
        };
        let (kind, span) = match ctx {
            SigTestContextAll::SigNameContext(c) => (self.signal_name(c.ID()), self.span(c)),
            SigTestContextAll::SigTickContext(c) => (K::Tick, self.span(c)),
            SigTestContextAll::SigBracketContext(c) => {
                return self.sig_expr_or_error(&c.sigExpr(), self.span(c));
            }
            SigTestContextAll::Error(c) => (K::Error, self.span(c)),
        };
        ast::SignalExpr { kind, span }
    }

    fn signal_name(&self, terminal: Option<Rc<Terminal<'_>>>) -> ast::SignalExprKind {
        match terminal.and_then(|terminal| self.ident(&*terminal.symbol)) {
            Some(name) => ast::SignalExprKind::Signal(name.name),
            None => ast::SignalExprKind::Error,
        }
    }

    fn sig_expr_or_error(
        &self,
        ctx: &Option<Rc<SigExprContextAll<'_>>>,
        around: Span,
    ) -> ast::SignalExpr {
        match ctx.as_deref() {
            Some(ctx) => self.sig_expr(ctx),
            None => signal_error(around),
        }
    }

    fn sig_expr(&self, ctx: &SigExprContextAll<'_>) -> ast::SignalExpr {
        use ast::SignalExprKind as K;

        let pair = |operands: Vec<Rc<SigExprContextAll<'_>>>, span: Span| {
            let mut operands = operands
                .iter()
                .map(|operand| Box::new(self.sig_expr(operand)));
            let lhs = operands
                .next()
                .unwrap_or_else(|| Box::new(signal_error(span)));
            let rhs = operands
                .next()
                .unwrap_or_else(|| Box::new(signal_error(span)));
            (lhs, rhs)
        };
        let (kind, span) = match ctx {
            SigExprContextAll::SigNotContext(c) => {
                let span = self.span(c);
                (
                    K::Not(Box::new(self.sig_expr_or_error(&c.sigExpr(), span))),
                    span,
                )
            }
            SigExprContextAll::SigAndContext(c) => {
                let span = self.span(c);
                let (lhs, rhs) = pair(c.sigExpr_all(), span);
                (K::And(lhs, rhs), span)
            }
            SigExprContextAll::SigOrContext(c) => {
                let span = self.span(c);
                let (lhs, rhs) = pair(c.sigExpr_all(), span);
                (K::Or(lhs, rhs), span)
            }
            SigExprContextAll::SigParenContext(c) => {
                return self.sig_expr_or_error(&c.sigExpr(), self.span(c));
            }
            SigExprContextAll::SigNestedContext(c) => {
                return self.sig_expr_or_error(&c.sigExpr(), self.span(c));
            }
            SigExprContextAll::SigAtomContext(c) => (self.signal_name(c.ID()), self.span(c)),
            SigExprContextAll::SigAtomTickContext(c) => (K::Tick, self.span(c)),
            SigExprContextAll::Error(c) => (K::Error, self.span(c)),
        };
        ast::SignalExpr { kind, span }
    }

    // -------------------------------------------------------------- data

    fn expr_or_error(&self, ctx: &ExprCtx<'_>, around: Span) -> ast::Expr {
        match ctx.as_deref() {
            Some(ctx) => self.expr(ctx),
            None => ast::Expr {
                kind: ast::ExprKind::Error,
                span: around,
            },
        }
    }

    fn expr(&self, ctx: &ExprContextAll<'_>) -> ast::Expr {
        use ast::ExprKind as E;

        let (kind, span) = match ctx {
            ExprContextAll::ParenContext(c) => {
                // The parentheses only group; keep their span.
                let span = self.span(c);
                (self.expr_or_error(&c.expr(), span).kind, span)
            }
            ExprContextAll::LiteralContext(c) => {
                let kind = match c.value.as_deref() {
                    Some(token) if token.get_token_index() >= 0 => {
                        let text = token.get_text();
                        match token.get_token_type() {
                            TOKEN_INT => E::Int(text.to_owned()),
                            TOKEN_FLOAT => E::Float(text.to_owned()),
                            TOKEN_STRING => {
                                let inner = &text[1..text.len() - 1];
                                E::String(inner.replace("\"\"", "\""))
                            }
                            _ => E::Bool(text == "true"),
                        }
                    }
                    _ => E::Error,
                };
                (kind, self.span(c))
            }
            ExprContextAll::SignalValueContext(c) => (
                self.label(c.signal.as_deref())
                    .map_or(E::Error, E::SignalValue),
                self.span(c),
            ),
            ExprContextAll::TrapValueContext(c) => (
                self.label(c.trap.as_deref()).map_or(E::Error, E::TrapValue),
                self.span(c),
            ),
            ExprContextAll::ApplyContext(c) => (
                match self.label(c.function.as_deref()) {
                    Some(function) => E::Apply {
                        function,
                        arguments: c.expr_all().iter().map(|e| self.expr(e)).collect(),
                    },
                    None => E::Error,
                },
                self.span(c),
            ),
            ExprContextAll::NameContext(c) => (
                c.ID()
                    .and_then(|name| self.ident(&*name.symbol))
                    .map_or(E::Error, |name| E::Name(name.name)),
                self.span(c),
            ),
            ExprContextAll::UnaryContext(c) => {
                let span = self.span(c);
                let op = match c.op.as_deref().map(|op| op.get_text()) {
                    Some("-") => Some(ast::UnaryOp::Neg),
                    Some("not") => Some(ast::UnaryOp::Not),
                    _ => None,
                };
                (
                    match op {
                        Some(op) => E::Unary {
                            op,
                            operand: Box::new(self.expr_or_error(&c.expr(), span)),
                        },
                        None => E::Error,
                    },
                    span,
                )
            }
            ExprContextAll::BinaryContext(c) => {
                let span = self.span(c);
                let op = c.op.as_deref().and_then(|op| binary_op(op.get_text()));
                (
                    match op {
                        Some(op) => E::Binary {
                            op,
                            lhs: Box::new(self.expr_or_error(&c.expr(0), span)),
                            rhs: Box::new(self.expr_or_error(&c.expr(1), span)),
                        },
                        None => E::Error,
                    },
                    span,
                )
            }
            ExprContextAll::Error(c) => (E::Error, self.span(c)),
        };
        ast::Expr { kind, span }
    }
}

fn binary_op(text: &str) -> Option<ast::BinaryOp> {
    use ast::BinaryOp as B;
    Some(match text {
        "*" => B::Mul,
        "/" => B::Div,
        "mod" => B::Mod,
        "+" => B::Add,
        "-" => B::Sub,
        "=" => B::Eq,
        "<>" => B::Ne,
        "<" => B::Lt,
        "<=" => B::Le,
        ">" => B::Gt,
        ">=" => B::Ge,
        "and" => B::And,
        "or" => B::Or,
        _ => return None,
    })
}

fn error(span: Span) -> ast::Statement {
    ast::Statement {
        kind: ast::StatementKind::Error,
        span,
    }
}

fn signal_error(span: Span) -> ast::SignalExpr {
    ast::SignalExpr {
        kind: ast::SignalExprKind::Error,
        span,
    }
}
