//! The documentation comments of `no-unknown-in-domain`: the tags whose type mentions `unknown` as a member, read
//! as the plugin's JSDoc parser reads them (`unknownMemberTags`). Only the tags that can be selected are parsed.
use crate::typescript::strings::is_space;
use fancy_regex::{Error, Regex};
use std::sync::LazyLock;

const SPACE: &str = r"[\t\n\x0B\x0C\r\p{Z}\x{FEFF}]";
const WORD: &str = "[A-Za-z0-9_]";

fn pattern(text: &str) -> Regex {
    Regex::new(&text.replace("SP", SPACE).replace("WD", WORD)).expect("pattern")
}

static NAME: LazyLock<Regex> = LazyLock::new(|| pattern(r"^(?:\[[^\]]*\]|[A-Za-z0-9_$.]+)"));
static STRING_LITERAL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"'[^']*'|"[^"]*"|`[^`]*`"#).expect("pattern"));
static UNKNOWN_WORD: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?<![A-Za-z0-9_$.])unknown(?![A-Za-z0-9_$])(?!SP*\??:)"));
static TAG_LINE: LazyLock<Regex> = LazyLock::new(|| pattern(r"^SP*@(WD+)"));
static COMMENT_PREFIX: LazyLock<Regex> = LazyLock::new(|| pattern(r"^SP*\*?SP?"));

const MEMBER_TAGS: [&str; 3] = ["param", "property", "prop"];
const OTHER_TYPE_TAGS: [&str; 6] = ["returns", "return", "type", "typedef", "satisfies", "this"];
const NAMED_TAGS: [&str; 4] = ["param", "property", "prop", "typedef"];
const CAUGHT_ERROR_NAMES: [&str; 2] = ["cause", "error"];

struct Tag {
    name: String,
    kind: Option<String>,
    given: Option<String>,
}

fn trim(text: &str) -> &str {
    text.trim_matches(is_space)
}

fn without_strings(kind: &str) -> String {
    STRING_LITERAL.replace_all(kind, "\"\"").into_owned()
}

fn take_type(text: &str) -> Option<(String, String)> {
    if !text.starts_with('{') {
        return None;
    }
    let mut depth = 0i32;
    for (index, character) in text.char_indices() {
        depth += match character {
            '{' => 1,
            '}' => -1,
            _ => 0,
        };
        if depth == 0 {
            return Some((trim(&text[1..index]).to_string(), trim(&text[index + 1..]).to_string()));
        }
    }
    None
}

fn parse_tag(tag: &str, body: &str) -> Result<Option<Tag>, Error> {
    let text = trim(body);
    let Some((kind, after)) = take_type(text) else {
        return Ok(None);
    };
    let given = if NAMED_TAGS.contains(&tag) {
        let Some(found) = NAME.find(&after)? else {
            return Ok(None);
        };
        Some(trim(found.as_str()).to_string())
    } else {
        None
    };
    Ok(Some(Tag {
        name: tag.to_string(),
        kind: Some(kind),
        given,
    }))
}

fn tags_of(comment: &str) -> Result<Vec<Tag>, Error> {
    let mut segments: Vec<(String, String)> = Vec::new();
    for line in comment.split('\n') {
        let cleaned = match COMMENT_PREFIX.find(line)? {
            Some(prefix) => &line[prefix.end()..],
            None => line,
        };
        let tagged = TAG_LINE.captures(cleaned)?;
        match tagged {
            Some(found) => {
                let whole = found.get(0).map_or(0, |matched| matched.end());
                segments.push((found[1].to_string(), format!("{}\n", &cleaned[whole..])));
            }
            None => {
                if let Some((_, text)) = segments.last_mut() {
                    text.push_str(cleaned);
                    text.push('\n');
                }
            }
        }
    }
    let mut tags = Vec::new();
    for (name, body) in segments
        .iter()
        .filter(|(name, _)| MEMBER_TAGS.contains(&name.as_str()) || OTHER_TYPE_TAGS.contains(&name.as_str()))
    {
        tags.extend(parse_tag(name, body)?);
    }
    Ok(tags)
}

fn mentions_word(kind: &str) -> Result<bool, Error> {
    UNKNOWN_WORD.is_match(&without_strings(kind))
}

/// The `{...}` and `(...) =>` regions of a type as UTF-16 offsets (the plugin's string indices), in one linear scan.
fn regions(text: &str) -> Vec<(usize, usize)> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut found = Vec::new();
    let mut open: Vec<(u16, usize)> = Vec::new();
    for (index, unit) in units.iter().copied().enumerate() {
        if unit == b'(' as u16 || unit == b'{' as u16 {
            open.push((unit, index));
        }
        if unit == b')' as u16 || unit == b'}' as u16 {
            let Some((kind, start)) = open.pop() else { continue };
            let arrow = || {
                let rest = &units[index + 1..];
                let skipped = rest
                    .iter()
                    .take_while(|unit| char::from_u32(u32::from(**unit)).is_some_and(is_space))
                    .count();
                rest[skipped..].starts_with(&[b'=' as u16, b'>' as u16])
            };
            if kind == b'{' as u16 || arrow() {
                found.push((start, index));
            }
        }
    }
    found
}

fn in_member_position(kind: &str) -> Result<bool, Error> {
    let text = without_strings(kind);
    let regions = regions(&text);
    let (mut byte, mut at) = (0, 0);
    for matched in UNKNOWN_WORD.find_iter(&text) {
        let matched = matched?;
        at += text[byte..matched.start()].encode_utf16().count();
        byte = matched.start();
        if regions.iter().any(|(start, end)| at > *start && at < *end) {
            return Ok(true);
        }
    }
    Ok(false)
}

fn is_caught_error_slot(tag: &Tag) -> bool {
    tag.kind.as_deref() == Some("unknown")
        && tag
            .given
            .as_deref()
            .is_some_and(|name| CAUGHT_ERROR_NAMES.contains(&name))
}

fn mentions_unknown_as_member(tag: &Tag) -> Result<bool, Error> {
    let Some(kind) = &tag.kind else { return Ok(false) };
    if MEMBER_TAGS.contains(&tag.name.as_str()) {
        return mentions_word(kind);
    }
    if OTHER_TYPE_TAGS.contains(&tag.name.as_str()) {
        in_member_position(kind)
    } else {
        Ok(false)
    }
}

/// Whether the text of a block comment (between `/*` and `*/`) is a documentation comment with such a tag.
/// A regex engine error (a backtrack limit) is returned, not read as "no match", so the caller can refuse the file.
pub fn has_unknown_member_tag(value: &str) -> Result<bool, Error> {
    if !value.starts_with('*') {
        return Ok(false);
    }
    for tag in tags_of(value)? {
        if mentions_unknown_as_member(&tag)? && !is_caught_error_slot(&tag) {
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::has_unknown_member_tag;

    fn hit(value: &str) -> bool {
        has_unknown_member_tag(value).expect("pattern")
    }

    #[test]
    fn arrow_parameter_after_an_astral_character_is_a_member_position() {
        assert!(hit("*\n * @returns {(a: unknown, b\u{1F600}: string) => void}\n "));
    }

    #[test]
    fn unknown_after_an_astral_character_in_an_object_type_is_a_member_position() {
        assert!(hit("*\n * @type {{ \u{1F600}: string, b: unknown }}\n "));
    }

    #[test]
    fn plain_return_type_is_not_a_member_position() {
        assert!(!hit("*\n * @returns {unknown}\n "));
    }

    #[test]
    fn long_nested_type_is_scanned() {
        let body = "{a: string}, ".repeat(20000);
        assert!(!hit(&format!("*\n * @returns {{Array<{body}string>}}\n ")));
        assert!(hit(&format!("*\n * @returns {{Array<{body}{{ a: unknown }}>}}\n ")));
    }
}
