//! Checks across modules: their names, and the modules that `run` names.

use std::collections::BTreeMap;

use crate::ast::Ident;
use crate::ast::{Module, Statement, StatementKind};
use crate::{Diagnostic, codes};

pub(crate) fn check(modules: &[Module], diagnostics: &mut Vec<Diagnostic>) {
    let mut by_name: BTreeMap<&str, &Module> = BTreeMap::new();
    for module in modules {
        let name = module.name.name.as_str();
        match by_name.get(name) {
            Some(first) => diagnostics.push(
                Diagnostic::error(
                    codes::DUPLICATE_MODULE,
                    format!("the module `{name}` is declared twice"),
                    module.name.span,
                )
                .label("declared again here")
                .secondary(first.name.span, "first declared here")
                .help("rename one of them; `run` finds a module by its name"),
            ),
            None => {
                by_name.insert(name, module);
            }
        }
    }

    for module in by_name.values() {
        for run in runs(module) {
            if !by_name.contains_key(run.name.as_str()) {
                diagnostics.push(unknown_module(run, &by_name));
            }
        }
    }

    recursion(&by_name, diagnostics);
}

fn unknown_module(run: &Ident, modules: &BTreeMap<&str, &Module>) -> Diagnostic {
    let mut diagnostic = Diagnostic::error(
        codes::UNKNOWN_MODULE,
        format!("no module named `{}`", run.name),
        run.span,
    )
    .label("not declared in any file of the program");
    let lower = run.name.to_lowercase();
    if let Some(similar) = modules.keys().find(|name| name.to_lowercase() == lower) {
        diagnostic = diagnostic.suggest(
            format!("module names are case-sensitive; did you mean `{similar}`?"),
            run.span,
            *similar,
        );
    } else {
        diagnostic =
            diagnostic.help("declare the module, or give the file that declares it with this one");
    }
    diagnostic
}

/// Reports each cycle of `run`s once, at the `run` that closes it.
fn recursion(modules: &BTreeMap<&str, &Module>, diagnostics: &mut Vec<Diagnostic>) {
    #[derive(Clone, Copy, PartialEq)]
    enum Mark {
        Active,
        Done,
    }
    fn visit<'a>(
        name: &'a str,
        modules: &BTreeMap<&str, &'a Module>,
        marks: &mut BTreeMap<&'a str, Mark>,
        path: &mut Vec<(&'a str, &'a Ident)>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        marks.insert(name, Mark::Active);
        let Some(module) = modules.get(name) else {
            return;
        };
        for run in runs(module) {
            let target = run.name.as_str();
            let Some(target_module) = modules.get(target) else {
                continue;
            };
            path.push((name, run));
            match marks.get(target) {
                Some(Mark::Active) => {
                    let start = path
                        .iter()
                        .position(|(from, _)| *from == target)
                        .unwrap_or(0);
                    diagnostics.push(cycle(target_module, &path[start..]));
                }
                Some(Mark::Done) => {}
                None => visit(
                    target_module.name.name.as_str(),
                    modules,
                    marks,
                    path,
                    diagnostics,
                ),
            }
            path.pop();
        }
        marks.insert(name, Mark::Done);
    }

    let mut marks = BTreeMap::new();
    for name in modules.keys() {
        if !marks.contains_key(name) {
            visit(name, modules, &mut marks, &mut Vec::new(), diagnostics);
        }
    }
}

fn cycle(start: &Module, path: &[(&str, &Ident)]) -> Diagnostic {
    let (_, closing) = path[path.len() - 1];
    let chain: Vec<&str> = path
        .iter()
        .map(|(from, _)| *from)
        .chain(std::iter::once(start.name.name.as_str()))
        .collect();
    let mut diagnostic = Diagnostic::error(
        codes::RECURSIVE_RUN,
        format!("the module `{}` runs itself", start.name.name),
        closing.span,
    )
    .label("this `run` closes the cycle");
    for (from, run) in &path[..path.len() - 1] {
        diagnostic = diagnostic.secondary(run.span, format!("`{from}` runs `{}` here", run.name));
    }
    diagnostic
        .note(format!("the cycle: {}", chain.join(" → ")))
        .note("`run` copies a module's body in place, so a cycle never ends")
        .help("repeat behaviour over time with `loop`, `every` or `repeat`")
}

/// The module names of every `run` in `module`, in source order.
fn runs(module: &Module) -> Vec<&Ident> {
    let mut found = Vec::new();
    if let Some(body) = &module.body {
        collect_runs(body, &mut found);
    }
    found
}

fn collect_runs<'a>(statement: &'a Statement, found: &mut Vec<&'a Ident>) {
    let mut all = |statements: &mut dyn Iterator<Item = &'a Statement>| {
        statements.for_each(|statement| collect_runs(statement, found));
    };
    // Every kind is listed, so that a new statement with a body cannot be
    // missed here without a compile error.
    match &statement.kind {
        StatementKind::Run { module, .. } => found.push(module),
        StatementKind::Present { cases, otherwise } => all(&mut cases
            .iter()
            .filter_map(|case| case.body.as_deref())
            .chain(otherwise.as_deref())),
        StatementKind::If {
            branches,
            otherwise,
        } => all(&mut branches
            .iter()
            .filter_map(|case| case.body.as_deref())
            .chain(otherwise.as_deref())),
        StatementKind::Sequence(statements) | StatementKind::Parallel(statements) => {
            all(&mut statements.iter())
        }
        StatementKind::Loop(body)
        | StatementKind::LoopEach { body, .. }
        | StatementKind::Repeat { body, .. }
        | StatementKind::Every { body, .. }
        | StatementKind::Suspend { body, .. }
        | StatementKind::Signal { body, .. }
        | StatementKind::Var { body, .. } => collect_runs(body, found),
        StatementKind::Abort { body, cases, .. } => all(&mut std::iter::once(&**body)
            .chain(cases.iter().filter_map(|case| case.body.as_deref()))),
        StatementKind::Await(cases) => {
            all(&mut cases.iter().filter_map(|case| case.body.as_deref()))
        }
        StatementKind::Trap { body, handlers, .. } => {
            all(&mut std::iter::once(&**body).chain(handlers.iter().map(|handler| &handler.body)))
        }
        StatementKind::Nothing
        | StatementKind::Pause
        | StatementKind::Halt
        | StatementKind::Emit { .. }
        | StatementKind::Sustain { .. }
        | StatementKind::Exit { .. }
        | StatementKind::Assign { .. }
        | StatementKind::Call { .. }
        | StatementKind::Error => {}
    }
}
