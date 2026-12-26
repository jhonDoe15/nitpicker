//! A Java tokenizer for a slice of a file, the way Error Prone reads the tokens of part of a tree: each token keeps
//! the comments written before it, and the end of the slice is a token too, holding the comments at the end.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tok {
    Identifier,
    /// A keyword javac counts as a modifier, or `<`, `>`, `>>`.
    Modifier,
    Other,
    End,
}

pub struct Token<'f> {
    pub kind: Tok,
    pub start: usize,
    pub end: usize,
    pub text: &'f str,
    /// Comments before the token: where each starts and its text.
    pub comments: Vec<(usize, &'f str)>,
}

const MODIFIERS: &[&str] = &[
    "public",
    "protected",
    "private",
    "abstract",
    "static",
    "final",
    "transient",
    "volatile",
    "synchronized",
    "native",
    "strictfp",
    "default",
];
const KEYWORDS: &[&str] = &[
    "abstract",
    "assert",
    "boolean",
    "break",
    "byte",
    "case",
    "catch",
    "char",
    "class",
    "const",
    "continue",
    "default",
    "do",
    "double",
    "else",
    "enum",
    "extends",
    "final",
    "finally",
    "float",
    "for",
    "goto",
    "if",
    "implements",
    "import",
    "instanceof",
    "int",
    "interface",
    "long",
    "native",
    "new",
    "package",
    "private",
    "protected",
    "public",
    "return",
    "short",
    "static",
    "strictfp",
    "super",
    "switch",
    "synchronized",
    "this",
    "throw",
    "throws",
    "transient",
    "try",
    "void",
    "volatile",
    "while",
    "true",
    "false",
    "null",
    "_",
];
const OPERATORS: &[&str] = &[
    ">>>=", "<<=", ">>=", ">>>", "...", "->", "::", "++", "--", "&&", "||", "==", "!=", "<=", ">=", "+=", "-=", "*=",
    "/=", "&=", "|=", "^=", "%=", "<<", ">>",
];

fn part(character: char) -> bool {
    character.is_alphanumeric() || matches!(character, '_' | '$')
}

/// The tokens of `text[from..to]`, offsets in the file.
pub fn tokens(text: &str, from: usize, to: usize) -> Vec<Token<'_>> {
    let slice = &text[from..to.max(from).min(text.len())];
    let mut out = Vec::new();
    let mut comments = Vec::new();
    let mut at = 0usize;
    while let Some(character) = slice[at..].chars().next() {
        let rest = &slice[at..];
        let start = from + at;
        if character.is_whitespace() {
            at += character.len_utf8();
        } else if let Some(length) = comment_length(rest) {
            comments.push((start, &rest[..length]));
            at += length;
        } else {
            let word = &rest[..word_length(rest, character)];
            out.push(Token {
                kind: kind_of(word, character),
                start,
                end: start + word.len(),
                text: word,
                comments: std::mem::take(&mut comments),
            });
            at += word.len();
        }
    }
    out.push(Token {
        kind: Tok::End,
        start: from + slice.len(),
        end: from + slice.len(),
        text: "",
        comments,
    });
    out
}

fn comment_length(rest: &str) -> Option<usize> {
    if rest.starts_with("//") {
        return Some(rest.find(['\n', '\r']).unwrap_or(rest.len()));
    }
    let body = rest.strip_prefix("/*")?;
    Some(body.find("*/").map_or(rest.len(), |close| close + 4))
}

fn word_length(rest: &str, character: char) -> usize {
    let is_fraction = character == '.' && rest[1..].starts_with(|next: char| next.is_ascii_digit());
    if character.is_ascii_digit() || is_fraction {
        number_length(rest)
    } else if part(character) {
        rest.find(|next: char| !part(next)).unwrap_or(rest.len())
    } else if rest.starts_with("\"\"\"") {
        let end = unescaped(rest, 3, |rest| rest.starts_with(b"\"\"\""));
        (end + 3).min(rest.len())
    } else if matches!(character, '"' | '\'') {
        let end = unescaped(rest, 1, |rest| rest[0] == character as u8 || rest[0] == b'\n');
        (end + 1).min(rest.len())
    } else {
        OPERATORS
            .iter()
            .find(|operator| rest.starts_with(*operator))
            .map_or(character.len_utf8(), |operator| operator.len())
    }
}

fn number_length(rest: &str) -> usize {
    let digits = rest.as_bytes();
    let goes_on = |end: &usize| {
        let byte = digits[*end];
        let exponent = matches!(digits[end - 1], b'e' | b'E' | b'p' | b'P') && matches!(byte, b'+' | b'-');
        byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'.' || exponent
    };
    1 + (1..digits.len()).take_while(goes_on).count()
}

/// The first place from `start` on where `ends` holds, leaving out what a backslash escapes.
fn unescaped(text: &str, start: usize, ends: impl Fn(&[u8]) -> bool) -> usize {
    let bytes = text.as_bytes();
    let mut at = start;
    while at < bytes.len() && !ends(&bytes[at..]) {
        at += if bytes[at] == b'\\' { 2 } else { 1 };
    }
    at
}

fn kind_of(word: &str, character: char) -> Tok {
    if MODIFIERS.contains(&word) || matches!(word, "<" | ">" | ">>") {
        Tok::Modifier
    } else if part(character) && !character.is_ascii_digit() && !KEYWORDS.contains(&word) {
        Tok::Identifier
    } else {
        Tok::Other
    }
}
