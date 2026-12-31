//! Whether Prettier surely parses a script. Its parsers refuse early errors that the formatter's parser leaves to a
//! checker, so a script with any diagnostic of a full semantic check is left to Prettier.
use oxc_allocator::Allocator;
use oxc_ast::ast::{NumericLiteral, StringLiteral};
use oxc_ast_visit::Visit;
use oxc_parser::Parser;
use oxc_semantic::SemanticBuilder;
use oxc_span::SourceType;

/// The start of an HTML-like comment, which some of Prettier's parsers refuse.
const HTML_COMMENT: &str = "<!--";

/// Legacy octal numbers and escapes, which the check above lets pass in TypeScript and Prettier refuses.
#[derive(Default)]
struct Octal {
    found: bool,
}

impl<'a> Visit<'a> for Octal {
    fn visit_numeric_literal(&mut self, number: &NumericLiteral<'a>) {
        let raw = number.raw.as_ref().map_or("", |raw| raw.as_str()).as_bytes();
        self.found |= matches!(raw, [b'0', second, ..] if second.is_ascii_digit());
    }

    fn visit_string_literal(&mut self, string: &StringLiteral<'a>) {
        let raw = string.raw.as_ref().map_or("", |raw| raw.as_str()).as_bytes();
        let mut bytes = raw.iter().copied();
        while let Some(byte) = bytes.next() {
            if byte != b'\\' {
                continue;
            }
            let mut rest = bytes.clone();
            self.found |= match bytes.next() {
                Some(b'1'..=b'9') => true,
                Some(b'0') => rest.nth(1).is_some_and(|next| next.is_ascii_digit()),
                _ => false,
            };
        }
    }
}

fn has_octal(program: &oxc_ast::ast::Program) -> bool {
    let mut search = Octal::default();
    search.visit_program(program);
    search.found
}

pub fn surely_parses(text: &str, source_type: SourceType) -> bool {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, text, source_type).parse();
    !text.contains(HTML_COMMENT)
        && parsed.diagnostics.is_empty()
        && !has_octal(&parsed.program)
        && SemanticBuilder::new()
            .with_check_syntax_error(true)
            .build(&parsed.program)
            .diagnostics
            .is_empty()
}
