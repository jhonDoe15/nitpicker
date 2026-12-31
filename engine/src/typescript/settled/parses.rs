//! Whether Prettier surely parses a script. Its parsers refuse early errors that the formatter's parser leaves to a
//! checker, so a script with any diagnostic of a full semantic check is left to Prettier.
use oxc_allocator::Allocator;
use oxc_ast::ast::{NumericLiteral, Program, RegExpLiteral, StringLiteral, TemplateElement};
use oxc_ast_visit::Visit;
use oxc_parser::Parser;
use oxc_semantic::SemanticBuilder;
use oxc_span::{SourceType, Span};

/// The start of an HTML-like comment, which some of Prettier's parsers refuse.
const HTML_COMMENT: &str = "<!--";

/// The literals of a script: whether one is a legacy octal number or escape, which the semantic check lets pass in
/// TypeScript and Prettier refuses, and where each text stands.
#[derive(Default)]
struct Literals {
    octal: bool,
    texts: Vec<Span>,
}

impl<'a> Visit<'a> for Literals {
    fn visit_numeric_literal(&mut self, number: &NumericLiteral<'a>) {
        let raw = number.raw.as_ref().map_or("", |raw| raw.as_str()).as_bytes();
        self.octal |= matches!(raw, [b'0', second, ..] if second.is_ascii_digit());
    }

    fn visit_template_element(&mut self, element: &TemplateElement<'a>) {
        self.texts.push(element.span);
    }

    fn visit_reg_exp_literal(&mut self, pattern: &RegExpLiteral<'a>) {
        self.texts.push(pattern.span);
    }

    fn visit_string_literal(&mut self, string: &StringLiteral<'a>) {
        self.texts.push(string.span);
        let raw = string.raw.as_ref().map_or("", |raw| raw.as_str()).as_bytes();
        let mut bytes = raw.iter().copied();
        while let Some(byte) = bytes.next() {
            if byte != b'\\' {
                continue;
            }
            let mut rest = bytes.clone();
            self.octal |= match bytes.next() {
                Some(b'1'..=b'9') => true,
                Some(b'0') => rest.nth(1).is_some_and(|next| next.is_ascii_digit()),
                _ => false,
            };
        }
    }
}

/// Whether no comment is an HTML-like one, `<!--` or `-->`, which some of Prettier's parsers refuse, and every
/// `<!--` stands in a literal or a comment, where it starts none.
fn has_no_html_comment(text: &str, program: &Program, texts: &[Span]) -> bool {
    let comments = || program.comments.iter().map(|comment| comment.span);
    if !comments().all(|span| text[span.start as usize..].starts_with('/')) {
        return false;
    }
    let mut quoting: Vec<Span> = texts.iter().copied().chain(comments()).collect();
    quoting.sort_unstable_by_key(|span| span.start);
    text.match_indices(HTML_COMMENT).all(|(at, _)| {
        let before = quoting.partition_point(|span| span.start as usize <= at);
        before > 0 && at + HTML_COMMENT.len() <= quoting[before - 1].end as usize
    })
}

pub fn surely_parses(text: &str, source_type: SourceType) -> bool {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, text, source_type).parse();
    if !parsed.diagnostics.is_empty() {
        return false;
    }
    let mut literals = Literals::default();
    literals.visit_program(&parsed.program);
    !literals.octal
        && has_no_html_comment(text, &parsed.program, &literals.texts)
        && SemanticBuilder::new()
            .with_check_syntax_error(true)
            .build(&parsed.program)
            .diagnostics
            .is_empty()
}

#[cfg(test)]
mod tests {
    use super::surely_parses;
    use oxc_span::SourceType;

    #[test]
    fn a_comment_start_in_a_literal_or_a_comment_is_no_comment() {
        let quoted = "// <!--\n/* <!-- */\nconst a = \"<!--\";\nconst b = /<!--/u;\nconst c = `${a}<!--${b}<!--`;\n";
        assert!(surely_parses(quoted, SourceType::ts()));
        assert!(surely_parses("const a = <b title=\"<!--\" />;\n", SourceType::tsx()));
    }

    #[test]
    fn a_comment_start_in_code_is_left_to_prettier() {
        for code in [
            "const a = 1; <!-- b\n",
            "<!-- b\nconst a = \"<!--\";\n",
            "const a = 1 <!--a;\n",
            "// <!--\n--> a\n",
        ] {
            for source in [SourceType::cjs(), SourceType::mjs(), SourceType::ts()] {
                assert!(!surely_parses(code, source), "{code}");
            }
        }
    }
}
