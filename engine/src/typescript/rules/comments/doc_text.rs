//! `shared/rules/doc-comments`: the description lines of a doc comment, whether its tags say more than the name, and
//! whether the description only restates the name or runs longer than its line budget.
use crate::typescript::strings::is_space;
use regex::Regex;
use std::sync::LazyLock;

const STOPWORDS: &[&str] = &[
    "a",
    "an",
    "the",
    "this",
    "that",
    "of",
    "for",
    "to",
    "in",
    "on",
    "by",
    "with",
    "and",
    "or",
    "is",
    "are",
    "be",
    "it",
    "its",
    "get",
    "gets",
    "set",
    "sets",
    "return",
    "returns",
    "function",
    "method",
    "component",
    "hook",
    "class",
    "type",
    "value",
    "given",
    "new",
    "current",
    "specified",
    "provided",
];
const SUFFIXES: [(&str, &str); 4] = [("ing", "e"), ("ed", "e"), ("es", ""), ("s", "")];
const MIN_STEM_LENGTH: usize = 3;
const NAMED_TAGS: &[&str] = &["param", "arg", "argument", "prop", "property", "template", "typeparam"];
const SECTION_TAGS: &[&str] = &[
    "example",
    "param",
    "arg",
    "argument",
    "return",
    "returns",
    "throws",
    "exception",
];
const THROWS_TAGS: &[&str] = &["throws", "exception"];
const METADATA_TAGS: &[&str] = &[
    "author",
    "since",
    "version",
    "see",
    "serial",
    "serialfield",
    "serialdata",
];
pub const MAX_DESCRIPTION_LINES: usize = 10;
pub const MAX_TYPE_DESCRIPTION_LINES: usize = 20;

static CAMEL: LazyLock<Regex> = LazyLock::new(|| Regex::new("([a-z])([A-Z])").expect("pattern"));
static CAPITALS: LazyLock<Regex> = LazyLock::new(|| Regex::new("([A-Z]+)([A-Z][a-z])").expect("pattern"));
static LETTER_DIGIT: LazyLock<Regex> = LazyLock::new(|| Regex::new("([A-Za-z])([0-9])").expect("pattern"));
static DIGIT_LETTER: LazyLock<Regex> = LazyLock::new(|| Regex::new("([0-9])([A-Za-z])").expect("pattern"));
static INLINE_TAG: LazyLock<Regex> = LazyLock::new(|| {
    let space = &crate::typescript::rules::urls::values::SPACE;
    let inner = &space[1..space.len() - 1];
    Regex::new(&format!(
        r"\{{@[0-9A-Za-z_]+(?-u:\b){space}*((?:[^{inner}}}][^}}]*)?)\}}"
    ))
    .expect("pattern")
});

pub enum Problem {
    Restating(String),
    Long { lines: usize, limit: usize },
}

pub fn js_trim(text: &str) -> &str {
    text.trim_matches(is_space)
}

fn is_word_byte(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '_'
}

/// `/^@[A-Za-z][\w-]*(?=[\s{]|$)/u`: the tag that starts a line, if it does.
pub fn block_tag(line: &str) -> Option<&str> {
    let rest = line.strip_prefix('@')?;
    if !rest.starts_with(|character: char| character.is_ascii_alphabetic()) {
        return None;
    }
    let length = rest
        .find(|character: char| !(is_word_byte(character) || character == '-'))
        .unwrap_or(rest.len());
    let after = rest[length..].chars().next();
    after
        .is_none_or(|character| is_space(character) || character == '{')
        .then(|| &line[..=length])
}

fn is_tag_section(line: &str) -> bool {
    let Some(rest) = line.strip_prefix('@') else {
        return false;
    };
    let length = rest
        .find(|character: char| !is_word_byte(character) && character != '-')
        .unwrap_or(rest.len());
    SECTION_TAGS.contains(&rest[..length].to_ascii_lowercase().as_str())
}

fn starts_block_tag(line: &str) -> bool {
    let Some(rest) = line.strip_prefix('@') else {
        return false;
    };
    if !rest.starts_with(|character: char| character.is_ascii_alphabetic()) {
        return false;
    }
    let length = rest
        .find(|character: char| !(is_word_byte(character) || character == '-'))
        .unwrap_or(rest.len());
    rest[length..]
        .chars()
        .next()
        .is_none_or(|character| is_space(character) || character == '{' || character == '[')
}

fn is_bullet(line: &str) -> bool {
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    let rest = if digits > 0 {
        line[digits..].strip_prefix(['.', ')'])
    } else {
        line.strip_prefix(['-', '*', '+', '\u{2022}'])
    };
    rest.is_some_and(|after| after.starts_with(is_space))
}

fn is_fence(line: &str) -> bool {
    line.starts_with("```") || line.starts_with("~~~")
}

/// `/^\s*\*+/u` taken off, then trimmed.
fn unmarked(raw: &str) -> &str {
    let spaced = raw.trim_start_matches(is_space);
    let line = if spaced.starts_with('*') {
        spaced.trim_start_matches('*')
    } else {
        raw
    };
    js_trim(line)
}

fn lines_of(text: &str, marked: bool) -> Vec<&str> {
    text.split('\n')
        .map(|raw| if marked { unmarked(raw) } else { js_trim(raw) })
        .collect()
}

fn paired_fences(lines: &[&str]) -> Vec<bool> {
    let fences: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, line)| is_fence(js_trim(line)))
        .map(|(index, _)| index)
        .collect();
    let kept = if fences.len().is_multiple_of(2) {
        &fences[..]
    } else {
        &fences[..fences.len() - 1]
    };
    let mut paired = vec![false; lines.len()];
    for index in kept {
        paired[*index] = true;
    }
    paired
}

pub fn description_lines(text: &str) -> Vec<String> {
    let lines = lines_of(text, true);
    let fences = paired_fences(&lines);
    let mut description = Vec::new();
    let mut inside = false;
    for (index, line) in lines.iter().enumerate() {
        if fences[index] {
            inside = !inside;
        }
        if !inside && block_tag(line).is_some() {
            break;
        }
        if !line.is_empty() {
            description.push((*line).to_string());
        }
    }
    description
}

/// The text after a `{type}` that opens the text, counting code points the way the JavaScript slices code units.
fn after_type(text: &str) -> Option<String> {
    if !text.starts_with('{') {
        return None;
    }
    let mut depth: i64 = 0;
    for (index, character) in text.chars().enumerate() {
        depth += i64::from(character == '{') - i64::from(character == '}');
        if depth == 0 {
            let units: Vec<u16> = text.encode_utf16().skip(index + 1).collect();
            return Some(js_trim(&String::from_utf16_lossy(&units)).to_string());
        }
    }
    Some(String::new())
}

fn tag_content(line: &str) -> String {
    let tag = block_tag(line).unwrap_or("");
    let name = tag.get(1..).unwrap_or("").to_lowercase();
    let rest = js_trim(&line[tag.len()..]);
    let typed = after_type(rest);
    let named = NAMED_TAGS.contains(&name.as_str()) || (THROWS_TAGS.contains(&name.as_str()) && typed.is_none());
    let content = typed.unwrap_or_else(|| rest.to_string());
    if !named {
        return content;
    }
    let length = if content.starts_with('[')
        && let Some(close) = content.find(']')
    {
        close + 1
    } else {
        content.find(is_space).unwrap_or(content.len())
    };
    content[length..].to_string()
}

fn is_metadata_tag(line: &str) -> bool {
    block_tag(line).is_some_and(|tag| METADATA_TAGS.contains(&tag[1..].to_lowercase().as_str()))
}

pub fn tags_have_content(text: &str) -> bool {
    let lines = lines_of(text, true);
    let fences = paired_fences(&lines);
    let mut inside = false;
    let mut counted = false;
    for (index, line) in lines.iter().enumerate() {
        if fences[index] {
            inside = !inside;
        }
        let starts_tag = !inside && block_tag(line).is_some();
        if starts_tag {
            counted = !is_metadata_tag(line);
        }
        let content = if starts_tag {
            tag_content(line)
        } else {
            (*line).to_string()
        };
        if counted && content.chars().any(is_word_byte) {
            return true;
        }
    }
    false
}

fn words_of(text: &str) -> Vec<String> {
    let spaced = CAMEL.replace_all(text, "$1 $2");
    let spaced = CAPITALS.replace_all(&spaced, "$1 $2");
    let spaced = LETTER_DIGIT.replace_all(&spaced, "$1 $2");
    let spaced = DIGIT_LETTER.replace_all(&spaced, "$1 $2");
    spaced
        .split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_ascii_lowercase)
        .collect()
}

fn stem_variants(word: &str) -> Vec<String> {
    let mut variants = vec![word.to_string()];
    for (suffix, extra) in SUFFIXES {
        if word.ends_with(suffix) && word.len() - suffix.len() >= MIN_STEM_LENGTH {
            let stem = &word[..word.len() - suffix.len()];
            variants.push(stem.to_string());
            if !extra.is_empty() {
                variants.push(format!("{stem}{extra}"));
            }
        }
    }
    variants
}

fn without_inline_tags(text: &str) -> String {
    let end = text.rfind('}').map_or(0, |at| at + 1);
    format!("{}{}", INLINE_TAG.replace_all(&text[..end], " $1 "), &text[end..])
}

fn restates_name(lines: &[String], name: &str) -> bool {
    let description = words_of(&without_inline_tags(&lines.join(" ")));
    let stems: std::collections::HashSet<String> = words_of(name).iter().flat_map(|word| stem_variants(word)).collect();
    !description.is_empty()
        && description
            .iter()
            .filter(|word| !STOPWORDS.contains(&word.as_str()))
            .all(|word| stem_variants(word).iter().any(|variant| stems.contains(variant)))
}

fn prose_count(lines: &[String]) -> usize {
    let trimmed: Vec<&str> = lines.iter().map(String::as_str).collect();
    let fences = paired_fences(&trimmed);
    let (mut fenced, mut example) = (false, false);
    let mut count = 0;
    for (index, raw) in lines.iter().enumerate() {
        let line = js_trim(raw);
        let code = if fences[index] {
            fenced = !fenced;
            true
        } else if fenced {
            true
        } else {
            let tag = starts_block_tag(line);
            example = is_tag_section(line) || (example && !tag);
            example || tag || is_bullet(line)
        };
        count += usize::from(!code);
    }
    count
}

pub fn problem(name: Option<&str>, lines: &[String], detailed: bool, type_level: bool) -> Option<Problem> {
    if let Some(name) = name
        && !detailed
        && restates_name(lines, name)
    {
        return Some(Problem::Restating(name.to_string()));
    }
    let counted = prose_count(lines);
    let limit = if type_level {
        MAX_TYPE_DESCRIPTION_LINES
    } else {
        MAX_DESCRIPTION_LINES
    };
    (counted > limit).then_some(Problem::Long { lines: counted, limit })
}
