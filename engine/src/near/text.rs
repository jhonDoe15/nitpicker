use std::borrow::Cow;
use std::cmp::Ordering;
use std::fmt::Write;

const LONE_BASE: u32 = 0x10_f800;
const FIRST_RESERVED_HIGH: u32 = 0xdbfe;

pub fn lone_unit(character: char) -> Option<u32> {
    let point = character as u32;
    (point >= LONE_BASE).then(|| point - LONE_BASE + 0xd800)
}

fn units(text: &str) -> impl Iterator<Item = u32> + '_ {
    text.chars().flat_map(|character| {
        let point = character as u32;
        let (first, second) = match lone_unit(character) {
            Some(unit) => (unit, None),
            None if point > 0xffff => (
                0xd800 + ((point - 0x10000) >> 10),
                Some(0xdc00 + ((point - 0x10000) & 0x3ff)),
            ),
            None => (point, None),
        };
        std::iter::once(first).chain(second)
    })
}

pub fn compare_text(left: &str, right: &str) -> Ordering {
    let shared = left
        .bytes()
        .zip(right.bytes())
        .take_while(|(one, other)| one == other)
        .count();
    let mut start = shared;
    while !left.is_char_boundary(start) {
        start -= 1;
    }
    units(&left[start..]).cmp(units(&right[start..]))
}

fn joined(high: u32, low: u32) -> Option<char> {
    ((0xd800..0xdc00).contains(&high) && low >= 0xdc00)
        .then(|| char::from_u32(0x10000 + ((high - 0xd800) << 10) + (low - 0xdc00)))
        .flatten()
}

pub fn without_lone(text: &str) -> Cow<'_, str> {
    if !text.chars().any(|character| lone_unit(character).is_some()) {
        return Cow::Borrowed(text);
    }
    let mut characters = text.chars().peekable();
    let mut out = String::with_capacity(text.len());
    while let Some(character) = characters.next() {
        let Some(unit) = lone_unit(character) else {
            out.push(character);
            continue;
        };
        let whole = characters
            .peek()
            .and_then(|next| lone_unit(*next))
            .and_then(|low| joined(unit, low));
        if whole.is_some() {
            characters.next();
        }
        out.push(whole.unwrap_or('\u{fffd}'));
    }
    Cow::Owned(out)
}

fn lone_character(unit: u32) -> char {
    char::from_u32(LONE_BASE + unit - 0xd800).expect("mapped")
}

pub fn split_reserved(text: &str) -> Cow<'_, str> {
    if !text.as_bytes().contains(&0xf4) || !text.chars().any(|character| lone_unit(character).is_some()) {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len() + 4);
    for character in text.chars() {
        if lone_unit(character).is_none() {
            out.push(character);
            continue;
        }
        let offset = character as u32 - 0x10000;
        out.push(lone_character(0xd800 + (offset >> 10)));
        out.push(lone_character(0xdc00 + (offset & 0x3ff)));
    }
    Cow::Owned(out)
}

fn lone_escape(text: &str, at: usize) -> Option<u32> {
    let bytes = text.as_bytes();
    if bytes.get(at) != Some(&b'\\') || bytes.get(at + 1) != Some(&b'u') {
        return None;
    }
    let unit = u32::from_str_radix(text.get(at + 2..at + 6)?, 16).ok()?;
    (0xd800..=0xdfff).contains(&unit).then_some(unit)
}

pub fn mapped_surrogates(line: &str) -> Cow<'_, str> {
    let split = split_reserved(line);
    if !split.contains("\\u") {
        return split;
    }
    let line = &*split;
    let bytes = line.as_bytes();
    let (mut out, mut at, mut kept) = (String::with_capacity(line.len()), 0, 0);
    while at < bytes.len() {
        if bytes[at] != b'\\' {
            at += 1;
            continue;
        }
        match lone_escape(line, at) {
            Some(high) if high < FIRST_RESERVED_HIGH && lone_escape(line, at + 6).is_some_and(|low| low >= 0xdc00) => {
                at += 12;
            }
            Some(unit) => {
                out.push_str(&line[kept..at]);
                out.push(lone_character(unit));
                at += 6;
                kept = at;
            }
            None => at += 2,
        }
    }
    out.push_str(&line[kept..]);
    Cow::Owned(out)
}

pub fn json_text(out: &mut String, value: Option<&str>) {
    let Some(value) = value else {
        out.push_str("undefined");
        return;
    };
    out.push('"');
    let mut characters = value.chars().peekable();
    while let Some(mut character) = characters.next() {
        if let Some(unit) = lone_unit(character) {
            let low = characters.peek().and_then(|next| lone_unit(*next));
            let Some(whole) = low.and_then(|low| joined(unit, low)) else {
                write!(out, "\\u{unit:04x}").expect("write");
                continue;
            };
            characters.next();
            character = whole;
        }
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            control if (control as u32) < 0x20 => {
                write!(out, "\\u{:04x}", control as u32).expect("write");
            }
            other => out.push(other),
        }
    }
    out.push('"');
}

/// The text as JavaScript counts and cuts it.
pub fn utf16(text: &str) -> Vec<u16> {
    units(text).map(|unit| unit as u16).collect()
}

/// The text of cut units, where half of a pair is a lone surrogate again.
pub fn from_utf16(cut: &[u16]) -> String {
    char::decode_utf16(cut.iter().copied())
        .map(|unit| unit.unwrap_or_else(|half| lone_character(u32::from(half.unpaired_surrogate()))))
        .collect()
}

/// `a, b and c`.
pub fn list_names(names: &[String]) -> String {
    match names.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => names.concat(),
    }
}
