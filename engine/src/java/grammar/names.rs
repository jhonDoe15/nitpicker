use super::code::Code;
use crate::engine::source::{Names, walk};

/// The identifiers written with Unicode escapes, with the names javac reads for them (`\u00e9` is `é`).
pub fn escaped(text: &str, tree: &tree_sitter::Tree) -> Names {
    if !text.contains("\\u") {
        return Names::default();
    }
    let mut names = Vec::new();
    walk(tree.root_node(), |node| {
        if matches!(node.kind(), "identifier" | "type_identifier") {
            let written = &text[node.byte_range()];
            if written.contains('\\') {
                names.push((
                    node.start_byte(),
                    node.end_byte(),
                    super::literals::translated(written).into_iter().collect(),
                ));
            }
        }
    });
    Names::new(names)
}

const RESERVED: &[&str] = &[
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
    "var",
    "yield",
    "record",
    "sealed",
    "permits",
    "when",
    "module",
];

/// The grammar takes no Unicode escape in an identifier. In code, the backslash of each escape in a name becomes a
/// `_`, which keeps one identifier; the rules read the name `escaped` gives. A name that reads as a keyword (contextual
/// ones too), or an escape of a character that is not part of a name, is left, and the file stays broken.
pub(super) fn mask_escaped_names(text: &str, code: &Code, bytes: &mut Option<Vec<u8>>) {
    let raw = text.as_bytes();
    let code = code.bytes();
    let mut at = 0;
    while at < raw.len() {
        if !code[at] || !(raw[at] == b'\\' || part(raw[at])) || (at > 0 && code[at - 1] && part(raw[at - 1])) {
            at += 1;
            continue;
        }
        let name = Name::read(text, code, at);
        at = name.end.max(at + 1);
        if name.is_masked() {
            let bytes = bytes.get_or_insert_with(|| raw.to_vec());
            for escape in name.escapes {
                bytes[escape] = b'_';
            }
        }
    }
}

/// A name as javac reads it, with the places of its escapes.
struct Name {
    text: String,
    escapes: Vec<usize>,
    end: usize,
    /// Whether an escape that cannot be part of a name ends it.
    broken: bool,
}

/// The name's character at `at` that is written plainly, and its length.
fn written(text: &str, at: usize) -> Option<(char, usize)> {
    let character = text[at..].chars().next()?;
    let letter = if character.is_ascii() {
        part(text.as_bytes()[at])
    } else {
        character.is_alphanumeric()
    };
    letter.then_some((character, character.len_utf8()))
}

impl Name {
    fn read(text: &str, code: &[bool], start: usize) -> Name {
        let raw = text.as_bytes();
        let mut name = Name {
            text: String::new(),
            escapes: Vec::new(),
            end: start,
            broken: false,
        };
        while name.end < raw.len() && code[name.end] {
            let at = name.end;
            let escaped = raw[at] == b'\\';
            let next = if escaped {
                escape(&raw[at..]).filter(|(decoded, _)| decoded.is_alphanumeric() || matches!(decoded, '_' | '$'))
            } else {
                written(text, at)
            };
            let Some((character, length)) = next else {
                name.broken = escaped;
                break;
            };
            if escaped {
                name.escapes.push(at);
            }
            name.text.push(character);
            name.end += length;
        }
        name
    }

    fn is_masked(&self) -> bool {
        !self.escapes.is_empty()
            && !self.broken
            && !RESERVED.contains(&self.text.as_str())
            && !self.text.starts_with(|first: char| first.is_ascii_digit())
    }
}

fn part(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'$'
}

/// A Unicode escape at the start of `bytes`: the character and the length of the escape.
fn escape(bytes: &[u8]) -> Option<(char, usize)> {
    let mut at = 1;
    while bytes.get(at) == Some(&b'u') {
        at += 1;
    }
    if at == 1 {
        return None;
    }
    let digits = std::str::from_utf8(bytes.get(at..at + 4)?).ok()?;
    let unit = u32::from_str_radix(digits, 16).ok()?;
    Some((char::from_u32(unit)?, at + 4))
}

/// The grammar rejects a Unicode escape with more than one `u` (`\uuuu0041`) inside a string. Its backslash becomes
/// a `_`, which leaves plain text of the same length; the literal checks read the real text. An escape that
/// decodes to a quote, a backslash or a line break is left, so the file stays broken as before.
pub(super) fn mask_multi_u_escapes_in_strings(text: &str, code: &Code, bytes: &mut Option<Vec<u8>>) {
    let raw = text.as_bytes();
    let code = code.bytes();
    let mut backslashes = 0usize;
    for at in 0..raw.len() {
        let slash = raw[at] == b'\\';
        let run = backslashes;
        backslashes = if slash { backslashes + 1 } else { 0 };
        if code[at] || !slash || run % 2 == 1 || raw.get(at + 1) != Some(&b'u') || raw.get(at + 2) != Some(&b'u') {
            continue;
        }
        let Some((decoded, _)) = escape(&raw[at..]) else {
            continue;
        };
        if !matches!(decoded, '"' | '\\' | '\n' | '\r' | '\'') {
            bytes.get_or_insert_with(|| raw.to_vec())[at] = b'_';
        }
    }
}
