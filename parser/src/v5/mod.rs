//! The `v5` dialect: runs the generated parser and lowers its parse tree to
//! the AST. All contact with ANTLR types stays inside this module.

mod lower;

use antlr4rust::InputStream;
use antlr4rust::common_token_stream::CommonTokenStream;
use antlr4rust::parser::Parser as _;

use crate::errors::Collector;
use crate::generated::esterellexer::EsterelLexer;
use crate::generated::esterelparser::EsterelParser;
use crate::{Diagnostic, Parsed, Span, ast, codes};

/// Parses `source`, whose first byte is at offset `base` of the program's
/// joined text (see [`Sources`](crate::Sources)). Every span is shifted by it.
pub(crate) fn parse(source: &str, base: usize) -> Parsed {
    let collector = Collector::default();

    let mut lexer = EsterelLexer::new(InputStream::new(source));
    lexer.remove_error_listeners();
    lexer.add_error_listener(Box::new(collector.listener()));

    let mut parser = EsterelParser::new(CommonTokenStream::new(lexer));
    parser.remove_error_listeners();
    parser.add_error_listener(Box::new(collector.listener()));

    let tree = parser.program();
    let mut diagnostics = collector.into_diagnostics(source, base, "Esterel");

    let program = match tree {
        Ok(tree) => lower::program(&tree, source, base),
        Err(error) => {
            // The default error strategy recovers, so this is not expected.
            // Never return an empty program without saying why.
            if diagnostics.is_empty() {
                diagnostics.push(Diagnostic::error(
                    codes::SYNTAX_ERROR,
                    format!("the parser gave up: {error:?}"),
                    Span::new(base, base),
                ));
            }
            ast::Program {
                modules: Vec::new(),
            }
        }
    };

    diagnostics.sort_by_key(|diagnostic| diagnostic.primary.span.start);
    Parsed {
        program,
        diagnostics,
    }
}
