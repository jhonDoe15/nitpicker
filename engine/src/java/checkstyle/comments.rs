pub struct Comment {
    pub line: usize,
    pub col: usize,
    pub start: usize,
    pub end: usize,
    pub body: String,
}

/// Every `/** ... */` comment of a file outside string literals, in order.
pub fn javadoc_comments(text: &str) -> Vec<Comment> {
    let bytes = text.as_bytes();
    let mut comments = Vec::new();
    let (mut index, mut line, mut line_start) = (0, 1, 0);
    while index < bytes.len() {
        let end = token_end(bytes, index).min(bytes.len());
        let whole = &bytes[index..end];
        if whole.len() >= 5 && whole.starts_with(b"/**") && whole.ends_with(b"*/") {
            comments.push(Comment {
                line,
                col: text[line_start..index].encode_utf16().count(),
                start: index,
                end,
                body: text[index + 3..end - 2].to_string(),
            });
        }
        line += whole.iter().filter(|byte| **byte == b'\n').count();
        let last = whole.iter().rposition(|byte| *byte == b'\n');
        line_start = last.map_or(line_start, |last| index + last + 1);
        index = end;
    }
    comments
}

pub type Range = std::ops::Range<usize>;

/// Every comment of a file, of any kind, in order. A line comment ends before its line break.
pub fn all_comments(text: &str) -> Vec<Range> {
    let bytes = text.as_bytes();
    let mut comments = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        let end = token_end(bytes, index).min(bytes.len());
        if matches!(bytes[index..], [b'/', b'/' | b'*', ..]) {
            comments.push(index..end);
        }
        index = end;
    }
    comments
}

/// Whether a line with a part of a comment holds a character that takes two UTF-16 units, such as an emoji. Checkstyle
/// counts it as one column in some places and as two in others.
pub fn has_wide_character_beside_comment(text: &str) -> bool {
    let is_wide = |character: char| character.len_utf16() > 1;
    text.contains(is_wide)
        && all_comments(text).into_iter().any(|comment| {
            let start = text[..comment.start].rfind('\n').map_or(0, |end| end + 1);
            let end = text[comment.end..]
                .find('\n')
                .map_or(text.len(), |end| comment.end + end);
            text[start..end].contains(is_wide)
        })
}

/// Where the comment, literal or other character at `index` ends.
fn token_end(bytes: &[u8], index: usize) -> usize {
    let rest = &bytes[index..];
    let find = |end: &[u8]| rest.windows(end.len()).skip(2).position(|part| part == end);
    match rest {
        [b'/', b'/', ..] => find(b"\n").map_or(bytes.len(), |at| index + 2 + at),
        [b'/', b'*', ..] => find(b"*/").map_or(bytes.len(), |at| index + 2 + at + 2),
        [b'"', b'"', b'"', ..] => literal_end(bytes, index + 3, |rest| rest.starts_with(b"\"\"\"")) + 3,
        [quote @ (b'"' | b'\''), ..] => literal_end(bytes, index + 1, |rest| rest[0] == *quote || rest[0] == b'\n') + 1,
        _ => index + 1,
    }
}

/// The first place from `index` on, outside an escape, where a literal ends.
fn literal_end(bytes: &[u8], mut index: usize, ends: impl Fn(&[u8]) -> bool) -> usize {
    while index < bytes.len() && !ends(&bytes[index..]) {
        index += if bytes[index] == b'\\' { 2 } else { 1 };
    }
    index
}
