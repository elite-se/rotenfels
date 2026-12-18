//! The Esterel frontend: everything between the parser and the backends.
//!
//! [`analyze_files`] reads a program of one or more files and reports every
//! problem it finds. The kernel term ([`kernel::Term`]) and, from milestone
//! M6, the circuit are the forms that `codegen` and `verify` read; neither
//! ever sees the AST. See PLAN.md, section 5.
//!
//! This crate does no I/O, so that it compiles to WebAssembly.

pub mod codes;
pub mod kernel;
mod modules;
#[cfg(feature = "report")]
pub mod report;

pub use rotenfels_parser::{
    Code, Diagnostic, Dialect, Edit, Explanation, Label, Location, Severity, SourceFile, Sources,
    Span, Style, Suggestion, ast,
};

/// How to read a program.
#[derive(Clone, Debug, Default)]
pub struct Options {
    pub dialect: Dialect,
}

/// A program as far as it could be read, and every problem found in it.
#[derive(Clone, Debug)]
pub struct Analysis {
    /// The program's files. Every span indexes their joined text.
    pub sources: Sources,
    /// The modules of all files, in order.
    pub modules: Vec<ast::Module>,
    /// Every problem found, in source order.
    pub diagnostics: Vec<Diagnostic>,
}

impl Analysis {
    pub fn has_errors(&self) -> bool {
        self.diagnostics
            .iter()
            .any(|diagnostic| diagnostic.severity == Severity::Error)
    }

    pub fn module(&self, name: &str) -> Option<&ast::Module> {
        self.modules.iter().find(|module| module.name.name == name)
    }
}

/// Reads a program of one file.
pub fn analyze(name: &str, text: &str, options: &Options) -> Analysis {
    analyze_files(Sources::new(name, text), options)
}

/// Reads a program whose modules are spread over the files of `sources`, as
/// in `esterel a.strl b.strl`.
pub fn analyze_files(sources: Sources, options: &Options) -> Analysis {
    let mut modules = Vec::new();
    let mut diagnostics = Vec::new();
    for file in 0..sources.files().len() {
        let parsed = rotenfels_parser::parse_file(&sources, file, options.dialect);
        modules.extend(parsed.program.modules);
        diagnostics.extend(parsed.diagnostics);
    }

    modules::check(&modules, &mut diagnostics);

    diagnostics.sort_by_key(|diagnostic| diagnostic.primary.span.start);
    Analysis {
        sources,
        modules,
        diagnostics,
    }
}

/// Every diagnostic code with its explanation, in order of the codes.
pub fn explanations() -> Vec<&'static Explanation> {
    let mut all: Vec<&Explanation> = rotenfels_parser::codes::EXPLANATIONS
        .iter()
        .chain(codes::EXPLANATIONS)
        .collect();
    all.sort_by_key(|explanation| explanation.code.0);
    all
}

/// The explanation of one code. The lookup ignores case.
pub fn explain(code: &str) -> Option<&'static Explanation> {
    explanations()
        .into_iter()
        .find(|explanation| explanation.code.0.eq_ignore_ascii_case(code))
}
