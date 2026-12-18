use rotenfels_parser::ast::{
    Declaration, Direction, ExprKind, Module, SignalExpr, SignalExprKind, Statement, StatementKind,
};
use rotenfels_parser::{Dialect, Parsed, Sources, Span, parse, parse_file};

fn parse_ok(source: &str) -> Parsed {
    let parsed = parse(source, Dialect::V5);
    assert_eq!(parsed.diagnostics, [], "unexpected diagnostics");
    parsed
}

fn only_module(parsed: &Parsed) -> &Module {
    assert_eq!(parsed.program.modules.len(), 1);
    &parsed.program.modules[0]
}

/// The statement as an s-expression, for compact assertions.
fn tree(statement: &Statement) -> String {
    let all = |statements: &[Statement]| statements.iter().map(tree).collect::<Vec<_>>().join(" ");
    let body = |body: &Option<Box<Statement>>| body.as_deref().map_or("_".to_owned(), tree);
    match &statement.kind {
        StatementKind::Nothing => "nothing".to_owned(),
        StatementKind::Pause => "pause".to_owned(),
        StatementKind::Halt => "halt".to_owned(),
        StatementKind::Emit { signal, value } => match value {
            Some(_) => format!("(emit {} _)", signal.name),
            None => format!("(emit {})", signal.name),
        },
        StatementKind::Sequence(statements) => format!("(seq {})", all(statements)),
        StatementKind::Parallel(statements) => format!("(par {})", all(statements)),
        StatementKind::Loop(body) => format!("(loop {})", tree(body)),
        StatementKind::LoopEach { body, delay } => {
            format!("(loop {} each {})", tree(body), signal(&delay.signal))
        }
        StatementKind::Await(cases) => {
            let cases: Vec<String> = cases
                .iter()
                .map(|case| {
                    let immediate = if case.test.immediate {
                        "immediate "
                    } else {
                        ""
                    };
                    format!(
                        "{immediate}{} {}",
                        signal(&case.test.signal),
                        body(&case.body)
                    )
                })
                .collect();
            format!("(await {})", cases.join(" "))
        }
        StatementKind::Present { cases, otherwise } => {
            let cases: Vec<String> = cases
                .iter()
                .map(|case| format!("{} {}", signal(&case.test), body(&case.body)))
                .collect();
            format!("(present {} else {})", cases.join(" "), body(otherwise))
        }
        StatementKind::Trap { traps, body, .. } => {
            let names: Vec<&str> = traps.iter().map(|trap| trap.name.name.as_str()).collect();
            format!("(trap {} {})", names.join(" "), tree(body))
        }
        StatementKind::Exit { trap, .. } => format!("(exit {})", trap.name),
        StatementKind::Run {
            module, renamings, ..
        } => {
            let renamings: Vec<String> = renamings
                .iter()
                .map(|r| format!("{}/{}", r.actual.name, r.formal.name))
                .collect();
            format!("(run {} {})", module.name, renamings.join(" "))
        }
        other => format!("{other:?}"),
    }
}

fn signal(expr: &SignalExpr) -> String {
    match &expr.kind {
        SignalExprKind::Signal(name) => name.clone(),
        SignalExprKind::Tick => "tick".to_owned(),
        SignalExprKind::Not(operand) => format!("(not {})", signal(operand)),
        SignalExprKind::And(lhs, rhs) => format!("(and {} {})", signal(lhs), signal(rhs)),
        SignalExprKind::Or(lhs, rhs) => format!("(or {} {})", signal(lhs), signal(rhs)),
        SignalExprKind::Error => "?".to_owned(),
    }
}

#[test]
fn abro() {
    let parsed = parse_ok(
        "module ABRO:
         input A, B, R;
         output O;
         loop
           [await A || await B];
           emit O
         each R
         end module",
    );
    let module = only_module(&parsed);
    assert_eq!(module.name.name, "ABRO");
    let Declaration::Interface(inputs) = &module.declarations[0] else {
        panic!("expected the inputs first");
    };
    assert_eq!(inputs.direction, Direction::Input);
    assert_eq!(inputs.signals.len(), 3);
    assert_eq!(
        tree(module.body.as_ref().unwrap()),
        "(loop (seq (par (await A _) (await B _)) (emit O)) each R)"
    );
}

#[test]
fn parallel_binds_looser_than_sequence() {
    let parsed = parse_ok("module M: output A, B, C; emit A; pause || emit B; emit C end module");
    assert_eq!(
        tree(only_module(&parsed).body.as_ref().unwrap()),
        "(par (seq (emit A) pause) (seq (emit B) (emit C)))"
    );
}

#[test]
fn signal_expressions_and_immediate_delays() {
    let parsed = parse_ok(
        "module M: input A, B; output O;
         await immediate [A and not (B or tick)];
         present [A or B] then emit O end
         end module",
    );
    assert_eq!(
        tree(only_module(&parsed).body.as_ref().unwrap()),
        "(seq (await immediate (and A (not (or B tick))) _) (present (or A B) (emit O) else _))"
    );
}

#[test]
fn traps_runs_and_valued_emissions() {
    let parsed = parse_ok(
        "module M: output O : combine integer with +;
         trap T, U in
           run SUB [signal O / X; constant 3 / N] || exit U
         end trap;
         emit O(?O + 1)
         end module",
    );
    assert_eq!(
        tree(only_module(&parsed).body.as_ref().unwrap()),
        "(seq (trap T U (par (run SUB O/X 3/N) (exit U))) (emit O _))"
    );
}

#[test]
fn comments_and_a_period_end() {
    let parsed = parse_ok(
        "% a line comment
         module M:
         %{ a comment
            over lines }%
         output O;
         emit O % emit it
         .",
    );
    assert_eq!(
        tree(only_module(&parsed).body.as_ref().unwrap()),
        "(emit O)"
    );
}

#[test]
fn expressions_keep_their_precedence() {
    let parsed = parse_ok("module M: var x := 1 + 2 * 3 : integer in nothing end end module");
    let body = only_module(&parsed).body.as_ref().unwrap();
    let StatementKind::Var { variables, .. } = &body.kind else {
        panic!("expected a var");
    };
    let Some(init) = &variables[0].init else {
        panic!("expected an initial value");
    };
    let ExprKind::Binary { rhs, .. } = &init.kind else {
        panic!("expected a sum");
    };
    assert!(matches!(rhs.kind, ExprKind::Binary { .. }));
}

#[test]
fn spans_of_a_second_file_index_the_joined_text() {
    let mut sources = Sources::new("a.strl", "module A: nothing end module");
    let b = sources.add("b.strl", "module B: pause end module");
    let parsed = parse_file(&sources, b, Dialect::V5);
    let module = only_module(&parsed);
    let start = sources.files()[b].start;
    assert_eq!(module.name.span, Span::new(start + 7, start + 8));
    assert_eq!(sources.locate(module.name.span).to_string(), "b.strl:1:8");
}

#[test]
fn a_syntax_error_still_gives_the_rest_of_the_program() {
    let parsed = parse(
        "module A: emit end module module B: pause end module",
        Dialect::V5,
    );
    assert!(parsed.has_errors());
    assert!(
        parsed
            .program
            .modules
            .iter()
            .any(|module| module.name.name == "B")
    );
}
