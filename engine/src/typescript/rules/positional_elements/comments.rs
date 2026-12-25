//! `getCommentsBefore` over the file text: the comments between a node and the token before it, the hashbang
//! counted as a comment as ESLint keeps it.
use crate::typescript::ParsedFile;
use crate::typescript::rules::support::view::Node;
use crate::typescript::strings::is_space;
use regex::Regex;
use std::sync::LazyLock;

/// `(?:\{|:)\s*\[` with `\s` as JavaScript reads it.
static TUPLE_COMMENT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?:\{|:)[\t\n\x0B\x0C\r \x{A0}\x{1680}\x{2000}-\x{200A}\x{2028}\x{2029}\x{202F}\x{205F}\x{3000}\x{FEFF}]*\[",
    )
    .expect("pattern")
});

pub struct Comments<'a> {
    text: &'a str,
    /// Each comment as (start, end, value).
    spans: Vec<(u32, u32, &'a str)>,
}

/// White space as the compiler's scanner skips it between tokens.
fn is_gap(character: char) -> bool {
    is_space(character) || matches!(character, '\u{85}' | '\u{200b}')
}

impl<'a> Comments<'a> {
    pub fn of(file: &ParsedFile<'a>) -> Comments<'a> {
        let text = file.text;
        let mut spans = Vec::new();
        if let Some(line) = crate::typescript::hashbang(text) {
            spans.push((line.start as u32, line.end as u32, &text[line.start + 2..line.end]));
        }
        for comment in file.program.comments.iter() {
            let value = comment.content_span();
            spans.push((
                comment.span.start,
                comment.span.end,
                &text[value.start as usize..value.end as usize],
            ));
        }
        Comments { text, spans }
    }

    /// `sourceCode.getCommentsBefore(node)`, as values.
    fn before(&self, start: u32) -> Vec<&'a str> {
        let mut found = Vec::new();
        let mut at = start as usize;
        loop {
            at = self.text[..at].trim_end_matches(is_gap).len();
            let next = self.spans.partition_point(|(_, end, _)| (*end as usize) < at);
            match self.spans.get(next).filter(|(_, end, _)| *end as usize == at) {
                Some((comment_start, _, value)) if at > 0 => {
                    found.push(*value);
                    at = *comment_start as usize;
                }
                _ => break,
            }
        }
        found
    }

    /// `isTuple`: a comment before the node or one of its ancestors writes a tuple type (`{[A, B]}`, `: [`).
    pub fn is_tuple(&self, node: Node) -> bool {
        std::iter::once(node)
            .chain(node.ancestors())
            .filter(|node| !node.is("Program"))
            .any(|node| {
                self.before(node.start())
                    .iter()
                    .any(|value| TUPLE_COMMENT.is_match(value))
            })
    }
}
