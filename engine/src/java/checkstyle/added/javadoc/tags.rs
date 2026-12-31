//! The block tags of a documentation comment, read line by line.
use super::Doc;

const CODE: [&str; 3] = ["{@code", "{@literal", "{@snippet"];

/// A tag that starts a line.
pub struct Tag<'f> {
    pub line: usize,
    /// Whether it stands inside an inline tag that holds code.
    pub is_in_code: bool,
    /// 0-based UTF-16 column of the `@` in its line of the comment.
    pub column: usize,
    pub name: &'f str,
    /// The rest of the line.
    pub rest: &'f str,
}

pub fn block_tags(doc: Doc<'_>) -> Vec<Tag<'_>> {
    let mut code = Code::default();
    let mut tags = Vec::new();
    for (line, text) in doc.lines() {
        tags.extend(tag_of(line, text, code.is_open));
        code.read(text);
    }
    tags
}

/// The inline tags whose text is code. An unmatched brace before one keeps it open after its own end.
#[derive(Default)]
struct Code {
    depth: i32,
    is_open: bool,
}

impl Code {
    fn read(&mut self, text: &str) {
        for (at, brace) in text.match_indices(['{', '}']) {
            if brace == "{" {
                self.depth += 1;
                self.is_open |= CODE.iter().any(|tag| text[at..].starts_with(tag));
            } else {
                self.depth -= 1;
                self.is_open &= self.depth != 0;
            }
        }
    }
}

fn tag_of(line: usize, text: &str, is_in_code: bool) -> Option<Tag<'_>> {
    let trimmed = text.trim_start();
    let after = trimmed.strip_prefix('/').unwrap_or(trimmed).trim_start_matches('*');
    let tag = after.trim_start().strip_prefix('@')?;
    let end = tag.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(tag.len());
    let (name, rest) = tag.split_at(end);
    if name.is_empty() || !(rest.is_empty() || rest.starts_with(char::is_whitespace)) {
        return None;
    }
    let rest = rest.trim_end();
    Some(Tag {
        line,
        is_in_code,
        column: text[..text.len() - tag.len() - 1].encode_utf16().count(),
        name,
        rest: rest.strip_suffix("*/").unwrap_or(rest).trim(),
    })
}
