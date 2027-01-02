use std::collections::HashMap;
use std::sync::LazyLock;

use regex::{Captures, Regex};

pub const IDENTIFIER: &str = r"[\p{L}_$][\p{L}\p{N}_$]*";

fn type_pattern(anchor: &str) -> Regex {
    let text = format!(r"{anchor}(?:@\s*(interface)|(class|interface|enum|record))\s+({IDENTIFIER})");
    Regex::new(&text).expect("a valid pattern")
}

static TYPE: LazyLock<Regex> = LazyLock::new(|| type_pattern(""));
static TYPE_HERE: LazyLock<Regex> = LazyLock::new(|| type_pattern("^"));
static RESERVED: [&str; 6] = ["instanceof", "extends", "implements", "permits", "throws", "new"];

#[derive(Clone)]
pub struct TypeInfo {
    pub name: String,
    pub kind: String,
}

struct Pair {
    open: usize,
    close: usize,
    parent: Option<usize>,
}

pub struct Scope {
    pub chain: Vec<String>,
    pub kind: Option<TypeInfo>,
    pub declarable: bool,
}

pub struct Scopes {
    pairs: Vec<Pair>,
    types: HashMap<usize, TypeInfo>,
}

/// The bracket that closes the one at `open`, or the end of the code.
pub fn closing_index(code: &str, open: usize) -> usize {
    let bytes = code.as_bytes();
    let (opener, closer) = match bytes.get(open) {
        Some(b'{') => (b'{', b'}'),
        Some(b'[') => (b'[', b']'),
        _ => (b'(', b')'),
    };
    let mut depth = 0_i64;
    for (index, &byte) in bytes.iter().enumerate().skip(open) {
        if byte != opener && byte != closer {
            continue;
        }
        depth += if byte == bytes[open] { 1 } else { -1 };
        if depth == 0 {
            return index;
        }
    }
    code.len()
}

pub fn closing_angle(code: &str, open: usize) -> usize {
    let bytes = code.as_bytes();
    let mut depth = 0_i64;
    let mut index = open;
    while index < bytes.len() {
        let arrow = bytes[index] == b'-' && bytes.get(index + 1) == Some(&b'>');
        let change = match bytes[index] {
            b'<' => 1,
            b'>' => -1,
            _ => 0,
        };
        if arrow || change != 0 {
            depth += change;
            if depth == 0 {
                return index;
            }
        }
        index += if arrow { 2 } else { 1 };
    }
    code.len()
}

pub fn skip_space(code: &str, from: usize) -> usize {
    let rest = code.get(from..).unwrap_or_default();
    rest.find(|character: char| !character.is_whitespace())
        .map_or(code.len(), |at| from + at)
}

fn in_word(character: char) -> bool {
    static WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[\p{L}\p{N}_$.@]").expect("a valid pattern"));
    WORD.is_match(character.encode_utf8(&mut [0; 4]))
}

pub struct TypeMatch {
    pub end: usize,
    pub annotation: bool,
    pub keyword: String,
    pub name: String,
}

fn after_word(code: &str, at: usize) -> bool {
    code[..at].chars().next_back().is_some_and(in_word)
}

fn type_match(found: &Captures, offset: usize) -> Option<TypeMatch> {
    let whole = found.get(0)?;
    let annotation = found.get(1).is_some();
    let keyword = found.get(1).or_else(|| found.get(2))?.as_str().to_owned();
    let name = found.get(3)?.as_str().to_owned();
    Some(TypeMatch {
        end: offset + whole.end(),
        annotation,
        keyword,
        name,
    })
}

/// The type declaration that starts at `at`, whose keyword is not the tail of another word.
pub fn type_at(code: &str, at: usize) -> Option<TypeMatch> {
    let found = TYPE_HERE.captures(code.get(at..)?)?;
    if after_word(code, at) {
        None
    } else {
        type_match(&found, at)
    }
}

/// The first type declaration at or after `from` whose keyword is not the tail of another word.
fn type_from(code: &str, from: usize) -> Option<TypeMatch> {
    let mut position = from;
    while position <= code.len() {
        let found = TYPE.captures_at(code, position)?;
        let start = found.get(0)?.start();
        if !after_word(code, start) {
            return type_match(&found, 0);
        }
        position = start + 1;
    }
    None
}

pub fn is_reserved(name: &str) -> bool {
    RESERVED.contains(&name)
}

fn body_open(code: &str, from: usize) -> Option<usize> {
    let mut skip_until = from;
    for (index, &byte) in code.as_bytes().iter().enumerate().skip(from) {
        if index < skip_until || !matches!(byte, b'(' | b'{' | b';') {
            continue;
        }
        if byte == b'(' {
            skip_until = closing_index(code, index) + 1;
        } else {
            return (byte == b'{').then_some(index);
        }
    }
    None
}

fn is_type_name(code: &str, found: &TypeMatch) -> bool {
    let after = skip_space(code, found.end);
    let parameters = if code.as_bytes().get(after) == Some(&b'<') {
        skip_space(code, closing_angle(code, after) + 1)
    } else {
        after
    };
    let is_record = !found.annotation && found.keyword == "record";
    !is_reserved(&found.name) && (!is_record || code.as_bytes().get(parameters) == Some(&b'('))
}

fn type_bodies(code: &str) -> HashMap<usize, TypeInfo> {
    let mut types = HashMap::new();
    let mut position = 0;
    while let Some(found) = type_from(code, position) {
        position = found.end;
        if !is_type_name(code, &found) {
            continue;
        }
        if let Some(open) = body_open(code, found.end) {
            types.insert(
                open,
                TypeInfo {
                    name: found.name,
                    kind: found.keyword,
                },
            );
        }
    }
    types
}

fn brace_pairs(code: &str) -> Vec<Pair> {
    let mut pairs: Vec<Pair> = Vec::new();
    let mut open: Vec<usize> = Vec::new();
    for (index, byte) in code.bytes().enumerate() {
        if byte == b'{' {
            pairs.push(Pair {
                open: index,
                close: code.len(),
                parent: open.last().copied(),
            });
            open.push(pairs.len() - 1);
        } else if byte == b'}'
            && let Some(top) = open.pop()
        {
            pairs[top].close = index;
        }
    }
    pairs
}

impl Scopes {
    pub fn of(code: &str) -> Scopes {
        Scopes {
            pairs: brace_pairs(code),
            types: type_bodies(code),
        }
    }

    pub fn at(&self, offset: usize) -> Scope {
        let opened = self.pairs.partition_point(|pair| pair.open < offset);
        let mut current = opened.checked_sub(1);
        while let Some(pair) = current {
            if offset < self.pairs[pair].close {
                break;
            }
            current = self.pairs[pair].parent;
        }
        let type_of = |pair: usize| self.types.get(&self.pairs[pair].open);
        let mut chain: Vec<String> = std::iter::successors(current, |&pair| self.pairs[pair].parent)
            .filter_map(|pair| type_of(pair).map(|found| found.name.clone()))
            .collect();
        chain.reverse();
        Scope {
            chain,
            kind: current.and_then(|pair| type_of(pair).cloned()),
            declarable: current.is_none_or(|pair| type_of(pair).is_some()),
        }
    }
}
