//! The diagnostic codes that the parser reports.

use crate::diagnostic::{Code, Explanation};

pub const UNKNOWN_CHARACTER: Code = Code("E0001");
pub const SYNTAX_ERROR: Code = Code("E0002");

pub const EXPLANATIONS: &[Explanation] = &[
    Explanation {
        code: UNKNOWN_CHARACTER,
        summary: "a character that cannot start any token",
        text: include_str!("explanations/E0001.md"),
    },
    Explanation {
        code: SYNTAX_ERROR,
        summary: "a token that the grammar does not allow at this place",
        text: include_str!("explanations/E0002.md"),
    },
];
