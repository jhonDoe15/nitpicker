use std::sync::LazyLock;

use regex::Regex;

use super::scopes::{self, IDENTIFIER, Scope, TypeInfo};

macro_rules! pattern {
    ($name:ident, $text:expr) => {
        static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($text).expect("a valid pattern"));
    };
}

pattern!(ANNOTATION, &format!(r"^@\s*(?:{IDENTIFIER}(?:\s*\.\s*{IDENTIFIER})*)?"));
pattern!(ANNOTATION_TYPE, r"^@\s*interface(?-u:\b)");
pattern!(START_TOKEN, &format!(r"@|non-sealed|{IDENTIFIER}|\S"));
pattern!(HEADER, r"^[\p{L}\p{N}_$.<>\[\]?,&\s]+$");
pattern!(PARAMETER, &format!(r"^((?s:.)*?)({IDENTIFIER})((?:\s*\[\s*\])*)\s*$"));
pattern!(NAME_AT_END, &format!(r"(`[^`\n]+`|{IDENTIFIER})(?:\s*\[\s*\])*\s*$"));
pattern!(FINAL, r"(?-u:\b)final(?-u:\b)");
pattern!(SPACES, r"\s+");
pattern!(GENERIC, r"<[^<>]*>");

const MODIFIERS: [&str; 14] = [
    "public",
    "protected",
    "private",
    "static",
    "final",
    "abstract",
    "native",
    "synchronized",
    "transient",
    "volatile",
    "strictfp",
    "default",
    "sealed",
    "non-sealed",
];
const TYPE_KEYWORDS: [&str; 4] = ["class", "interface", "enum", "record"];
const NOT_DECLARATIONS: [&str; 19] = [
    "return", "throw", "new", "if", "else", "for", "while", "do", "switch", "case", "try", "assert", "yield",
    "package", "import", "module", "open", "this", "super",
];

pub struct Declared {
    pub name: String,
    pub parameters: Option<String>,
    pub is_type: bool,
}

struct Header<'a> {
    text: &'a str,
    stop: &'a str,
    at: usize,
}

fn after_annotation(code: &str, at: usize) -> usize {
    let end = at + ANNOTATION.find(&code[at..]).map_or(0, |found| found.len());
    let next = scopes::skip_space(code, end);
    if code.as_bytes().get(next) == Some(&b'(') {
        scopes::closing_index(code, next) + 1
    } else {
        end
    }
}

fn declaration_start(code: &str, from: usize) -> usize {
    let mut skip_until = from;
    for found in START_TOKEN.find_iter(code.get(from..).unwrap_or_default()) {
        let (index, token) = (from + found.start(), found.as_str());
        if index < skip_until || MODIFIERS.contains(&token) {
            continue;
        }
        if token != "@" || ANNOTATION_TYPE.is_match(&code[index..]) {
            return index;
        }
        skip_until = after_annotation(code, index);
    }
    code.len()
}

fn without_annotations(text: &str) -> String {
    let mut kept = Vec::new();
    let mut start = 0;
    for (index, _) in text.match_indices('@') {
        if index >= start {
            kept.push(&text[start..index]);
            start = after_annotation(text, index);
        }
    }
    kept.push(text.get(start..).unwrap_or_default());
    kept.join(" ")
}

fn top_level_parts(text: &str) -> Vec<&str> {
    let bytes = text.as_bytes();
    let mut parts = Vec::new();
    let (mut depth, mut start) = (0_usize, 0);
    for (index, &byte) in bytes.iter().enumerate() {
        if b"([{<".contains(&byte) {
            depth += 1;
        } else if b")]}>".contains(&byte) && !(byte == b'>' && index > 0 && bytes[index - 1] == b'-') {
            depth = depth.saturating_sub(1);
        } else if byte == b',' && depth == 0 {
            parts.push(&text[start..index]);
            start = index + 1;
        }
    }
    parts.push(&text[start..]);
    parts
        .into_iter()
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect()
}

fn parameter_types(code: &str, open: usize) -> String {
    let inside = code
        .get(open + 1..scopes::closing_index(code, open))
        .unwrap_or_default();
    let types: Vec<String> = top_level_parts(inside)
        .into_iter()
        .map(|part| {
            let plain = without_annotations(part);
            let plain = FINAL.replace_all(&plain, " ");
            let kind = PARAMETER
                .captures(&plain)
                .map_or_else(|| plain.to_string(), |found| format!("{}{}", &found[1], &found[3]));
            SPACES.replace_all(&kind, "").into_owned()
        })
        .collect();
    types.join(",")
}

fn name_at_end(header: &str) -> Option<String> {
    NAME_AT_END.captures(header).map(|found| found[1].replace('`', ""))
}

fn header_until<'a>(code: &'a str, from: usize, stops: &str) -> Header<'a> {
    let bytes = code.as_bytes();
    let mut depth = 0_usize;
    let mut index = from;
    while index < bytes.len() {
        let arrow = bytes[index] == b'-' && bytes.get(index + 1) == Some(&b'>');
        if arrow {
            index += 2;
            continue;
        }
        match bytes[index] {
            b'<' => depth += 1,
            b'>' => depth = depth.saturating_sub(1),
            byte if depth == 0 && stops.as_bytes().contains(&byte) => {
                return Header {
                    text: code[from..index].trim(),
                    stop: &code[index..=index],
                    at: index,
                };
            }
            _ => {}
        }
        index += 1;
    }
    Header {
        text: code.get(from..).unwrap_or_default().trim(),
        stop: "",
        at: code.len(),
    }
}

fn without_generics(text: &str) -> String {
    let mut current = text.to_owned();
    loop {
        let next = GENERIC.replace_all(&current, " ").into_owned();
        if next == current {
            return current;
        }
        current = next;
    }
}

fn member_kind(header: &Header, kind: &TypeInfo) -> Option<&'static str> {
    let text = without_annotations(header.text);
    let plain = without_generics(&text);
    let words: Vec<&str> = plain.split_whitespace().collect();
    let name = name_at_end(&text)?;
    if !HEADER.is_match(&text) || words.first().is_some_and(|word| NOT_DECLARATIONS.contains(word)) {
        return None;
    }
    let stop = header.stop;
    if words.len() > 1 {
        if stop == "(" {
            return Some("method");
        }
        return ",;=}".contains(stop).then_some("field");
    }
    if kind.kind == "enum" && name != kind.name {
        return "(,;{}".contains(stop).then_some("constant");
    }
    (name == kind.name && "({".contains(stop)).then_some("constructor")
}

fn member_declaration(code: &str, at: usize, kind: &TypeInfo) -> Option<Declared> {
    let header = header_until(code, at, "({;=,)}");
    let member = member_kind(&header, kind)?;
    let name = name_at_end(&without_annotations(header.text))?;
    let callable = member == "method" || member == "constructor" && header.stop == "(";
    let parameters = callable.then(|| parameter_types(code, header.at));
    Some(Declared {
        name,
        parameters,
        is_type: false,
    })
}

fn type_declaration(code: &str, at: usize) -> Option<Declared> {
    let found = scopes::type_at(code, at)?;
    (!scopes::is_reserved(&found.name)).then(|| Declared {
        name: found.name,
        parameters: None,
        is_type: true,
    })
}

pub fn declaration_at(code: &str, from: usize, scope: &Scope) -> Option<Declared> {
    let at = declaration_start(code, from);
    let keyword = START_TOKEN
        .find(code.get(at..).unwrap_or_default())
        .map_or("", |found| found.as_str());
    if code.as_bytes().get(at) == Some(&b'@') || TYPE_KEYWORDS.contains(&keyword) {
        return type_declaration(code, at);
    }
    member_declaration(code, at, scope.kind.as_ref()?)
}
