//! Identifiers and keywords of the compiler's scanner. `identifiers.tsv` lists the non-ASCII code points the
//! compiler takes as identifier start and part characters; `parity/typescript-identifier-ranges.mts` writes it.
use super::literals::encoded;
use super::scanner::{IDENTIFIER, Kind, PRIVATE_IDENTIFIER, Scanner, UNKNOWN, char_size};
use std::sync::LazyLock;

pub const IMPORT: Kind = 102;
pub const EXPORT: Kind = 95;
pub const TYPE: Kind = 156;
pub const FROM: Kind = 161;
pub const AS: Kind = 130;
pub const REQUIRE: Kind = 149;
pub const MODULE: Kind = 144;
pub const DECLARE: Kind = 138;
/// Any other keyword: `preProcessFile` only asks whether a token is one.
const OTHER_KEYWORD: Kind = 83;

const KEYWORDS: [&str; 84] = [
    "abstract",
    "accessor",
    "any",
    "as",
    "asserts",
    "assert",
    "bigint",
    "boolean",
    "break",
    "case",
    "catch",
    "class",
    "continue",
    "const",
    "constructor",
    "debugger",
    "declare",
    "default",
    "defer",
    "delete",
    "do",
    "else",
    "enum",
    "export",
    "extends",
    "false",
    "finally",
    "for",
    "from",
    "function",
    "get",
    "if",
    "implements",
    "import",
    "in",
    "infer",
    "instanceof",
    "interface",
    "intrinsic",
    "is",
    "keyof",
    "let",
    "module",
    "namespace",
    "never",
    "new",
    "null",
    "number",
    "object",
    "package",
    "private",
    "protected",
    "public",
    "override",
    "out",
    "readonly",
    "require",
    "global",
    "return",
    "satisfies",
    "set",
    "static",
    "string",
    "super",
    "switch",
    "symbol",
    "this",
    "throw",
    "true",
    "try",
    "type",
    "typeof",
    "undefined",
    "unique",
    "unknown",
    "using",
    "var",
    "void",
    "while",
    "with",
    "yield",
    "async",
    "await",
    "of",
];

struct Tables {
    start: Vec<(i32, i32)>,
    part: Vec<(i32, i32)>,
}

static TABLES: LazyLock<Tables> = LazyLock::new(|| {
    let line = |name: &str| -> Vec<(i32, i32)> {
        let text = include_str!("identifiers.tsv");
        let ranges = text
            .lines()
            .find_map(|line| line.strip_prefix(name)?.strip_prefix('\t'))
            .expect("listed");
        let bound = |hex: &str| i32::from_str_radix(hex, 16).expect("hex code point");
        ranges
            .split(',')
            .filter_map(|run| run.split_once('-'))
            .map(|(low, high)| (bound(low), bound(high)))
            .collect()
    };
    Tables {
        start: line("start"),
        part: line("part"),
    }
});

fn listed(ranges: &[(i32, i32)], code: i32) -> bool {
    let at = ranges.partition_point(|&(_, high)| high < code);
    ranges.get(at).is_some_and(|&(low, _)| low <= code)
}

pub fn is_identifier_start(ch: i32) -> bool {
    matches!(ch, 65..=90 | 97..=122 | 36 | 95) || (ch > 127 && listed(&TABLES.start, ch))
}

pub fn is_identifier_part(ch: i32) -> bool {
    matches!(ch, 65..=90 | 97..=122 | 48..=57 | 36 | 95) || (ch > 127 && listed(&TABLES.part, ch))
}

/// `getIdentifierToken`: keywords are looked up on the cooked text.
fn identifier_token(value: &[u16]) -> Kind {
    if !(2..=12).contains(&value.len()) || !(97..=122).contains(&value[0]) {
        return IDENTIFIER;
    }
    let text = String::from_utf16_lossy(value);
    match text.as_str() {
        "import" => IMPORT,
        "export" => EXPORT,
        "type" => TYPE,
        "from" => FROM,
        "as" => AS,
        "require" => REQUIRE,
        "module" => MODULE,
        "declare" => DECLARE,
        other if KEYWORDS.contains(&other) => OTHER_KEYWORD,
        _ => IDENTIFIER,
    }
}

pub fn is_keyword(token: Kind) -> bool {
    (83..=166).contains(&token)
}

impl Scanner<'_> {
    /// `scanIdentifierParts`: the cooked rest of an identifier.
    fn scan_identifier_parts(&mut self) -> Vec<u16> {
        let mut result = Vec::new();
        let mut start = self.state.pos;
        while self.state.pos < self.end {
            let ch = self.code_point(self.state.pos);
            if is_identifier_part(ch) {
                self.state.pos += char_size(ch);
            } else if ch == 92 {
                let extended = self.peek_extended_unicode_escape();
                if extended >= 0 && i32::try_from(extended).is_ok_and(is_identifier_part) {
                    let escaped = self.scan_extended_unicode_escape();
                    result.extend(escaped);
                    start = self.state.pos;
                    continue;
                }
                let escaped = self.peek_unicode_escape();
                if !(escaped >= 0 && is_identifier_part(escaped)) {
                    break;
                }
                result.extend_from_slice(self.slice(start, self.state.pos));
                result.extend(encoded(u32::try_from(escaped).unwrap_or_default()));
                self.state.pos += 6;
                start = self.state.pos;
            } else {
                break;
            }
        }
        result.extend_from_slice(self.slice(start, self.state.pos));
        result
    }

    /// `scanIdentifier`: `None` when `ch` cannot start one.
    pub fn scan_identifier(&mut self, ch: i32) -> Option<Kind> {
        if !is_identifier_start(ch) {
            return None;
        }
        self.state.pos += char_size(ch);
        let mut last = ch;
        while self.state.pos < self.end {
            last = self.code_point(self.state.pos);
            if !is_identifier_part(last) {
                break;
            }
            self.state.pos += char_size(last);
        }
        let mut value = self.slice(self.state.token_start, self.state.pos).to_vec();
        if last == 92 {
            value.extend(self.scan_identifier_parts());
        }
        let token = identifier_token(&value);
        self.state.value = value;
        Some(token)
    }

    /// `checkForIdentifierStartAfterNumericLiteral`: a lone `n` stays part of the literal, anything else is
    /// scanned again as the next token.
    pub fn identifier_after_number(&mut self) {
        if !is_identifier_start(self.code_point(self.state.pos)) {
            return;
        }
        let start = self.state.pos;
        let parts = self.scan_identifier_parts();
        if !(parts.len() == 1 && self.at(start) == 110) {
            self.state.pos = start;
        }
    }

    /// An identifier written with a unicode escape first, else an unknown character.
    pub fn scan_backslash(&mut self) -> Kind {
        let extended = self.peek_extended_unicode_escape();
        if extended >= 0 && i32::try_from(extended).is_ok_and(is_identifier_start) {
            let mut value = self.scan_extended_unicode_escape();
            value.extend(self.scan_identifier_parts());
            let token = identifier_token(&value);
            self.state.value = value;
            return token;
        }
        let escaped = self.peek_unicode_escape();
        if escaped >= 0 && is_identifier_start(escaped) {
            self.state.pos += 6;
            let mut value = encoded(u32::try_from(escaped).unwrap_or_default());
            value.extend(self.scan_identifier_parts());
            let token = identifier_token(&value);
            self.state.value = value;
            return token;
        }
        self.state.pos += 1;
        UNKNOWN
    }

    /// `#`: a private name, or an unknown `#!` past the start of the file.
    pub fn scan_hash(&mut self) -> Kind {
        let pos = self.state.pos;
        if pos != 0 && self.at(pos + 1) == 33 {
            self.state.pos += 1;
            return UNKNOWN;
        }
        let after = self.code_point(pos + 1);
        if after == 92 {
            self.state.pos += 1;
            let extended = self.peek_extended_unicode_escape();
            if extended >= 0 && i32::try_from(extended).is_ok_and(is_identifier_start) {
                self.scan_extended_unicode_escape();
                self.scan_identifier_parts();
                return PRIVATE_IDENTIFIER;
            }
            let escaped = self.peek_unicode_escape();
            if escaped >= 0 && is_identifier_start(escaped) {
                self.state.pos += 6;
                self.scan_identifier_parts();
                return PRIVATE_IDENTIFIER;
            }
            self.state.pos -= 1;
        }
        self.state.pos += 1;
        if is_identifier_start(after) {
            self.scan_identifier(after);
        }
        PRIVATE_IDENTIFIER
    }
}
