//! The diagnostic codes that this crate reports. The parser's own codes are in
//! `rotenfels_parser::codes`.
//!
//! Ranges: `E00xx` syntax (parser), `E01xx` modules and names, `E02xx` types,
//! `E03xx` causality and time, `E04xx` kernel terms.

use crate::{Code, Explanation};

pub const DUPLICATE_MODULE: Code = Code("E0101");
pub const UNKNOWN_MODULE: Code = Code("E0102");
pub const RECURSIVE_RUN: Code = Code("E0103");
pub const ABBREVIATION_IN_KERNEL: Code = Code("E0401");
pub const EXIT_WITHOUT_TRAP: Code = Code("E0402");

macro_rules! explanations {
    ($($code:ident: $summary:literal,)*) => {
        pub const EXPLANATIONS: &[Explanation] = &[$(
            Explanation {
                code: $code,
                summary: $summary,
                text: include_str!(concat!("explanations/", stringify!($code), ".md")),
            },
        )*];
    };
}

explanations! {
    DUPLICATE_MODULE: "two modules with the same name",
    UNKNOWN_MODULE: "a `run` of a module that the program does not declare",
    RECURSIVE_RUN: "a module that runs itself, directly or through others",
    ABBREVIATION_IN_KERNEL: "an abbreviation such as `s ≫ p` where only the kernel is allowed",
    EXIT_WITHOUT_TRAP: "an exit code that leaves more traps than surround it",
}
