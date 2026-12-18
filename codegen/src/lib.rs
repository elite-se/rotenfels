//! Code generation: C (milestone M7) and LLVM IR as text (M9).
//!
//! Reads the circuits of `rotenfels_core` and nothing else: never the AST,
//! never the kernel terms. A circuit sorted by its dependencies is the body of
//! one `step` function; its registers are the program's state. Each wire
//! links to the statement it came from, which becomes a `#line` directive in
//! C and debug information in LLVM IR, so that a debugger shows the `.strl`
//! source. See PLAN.md, sections 2 and 5.5.
//!
//! The output is text, so this crate links no compiler and builds for
//! WebAssembly: the web app can show the code next to the source.

/// A language to generate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// C99, compiled with any C compiler.
    C,
    /// LLVM IR in its text form (`.ll`), for `clang` or `llc`.
    LlvmIr,
}

impl Target {
    pub const ALL: &[Target] = &[Target::C, Target::LlvmIr];

    /// The name used on the command line.
    pub fn name(self) -> &'static str {
        match self {
            Target::C => "c",
            Target::LlvmIr => "llvm",
        }
    }

    /// The extension of the files written.
    pub fn extension(self) -> &'static str {
        match self {
            Target::C => "c",
            Target::LlvmIr => "ll",
        }
    }
}
