use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Map, Value};

use super::members::Declared;

static BLOCK_TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^@[A-Za-z][A-Za-z0-9_-]*").expect("a valid pattern"));
static NAME_WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:\[[^\]]*\]|\S+)").expect("a valid pattern"));

const NAMED_TAGS: [&str; 7] = ["param", "arg", "argument", "prop", "property", "template", "typeparam"];
const METADATA_TAGS: [&str; 7] = [
    "author",
    "since",
    "version",
    "see",
    "serial",
    "serialfield",
    "serialdata",
];

fn block_tag(line: &str) -> Option<&str> {
    let tag = BLOCK_TAG.find(line)?;
    let next = line[tag.end()..].chars().next();
    next.is_none_or(|next| next.is_whitespace() || next == '{' || next == '[')
        .then(|| tag.as_str())
}

fn paired_fences(lines: &[&str]) -> HashSet<usize> {
    let mut fences: Vec<usize> = (0..lines.len())
        .filter(|&index| lines[index].starts_with("```") || lines[index].starts_with("~~~"))
        .collect();
    if fences.len() % 2 == 1 {
        fences.pop();
    }
    fences.into_iter().collect()
}

fn description_lines<'a>(lines: &[&'a str], fences: &HashSet<usize>) -> Vec<&'a str> {
    let mut description = Vec::new();
    let mut inside_fence = false;
    for (index, &line) in lines.iter().enumerate() {
        if fences.contains(&index) {
            inside_fence = !inside_fence;
        }
        if !inside_fence && block_tag(line).is_some() {
            break;
        }
        if !line.is_empty() {
            description.push(line);
        }
    }
    description
}

fn after_type(text: &str) -> Option<&str> {
    if !text.starts_with('{') {
        return None;
    }
    let mut depth = 0_i64;
    for (index, character) in text.char_indices() {
        depth += i64::from(character == '{') - i64::from(character == '}');
        if depth == 0 {
            return Some(text[index + 1..].trim());
        }
    }
    Some("")
}

fn tag_content(line: &str, tag: &str) -> String {
    let name = tag[1..].to_ascii_lowercase();
    let rest = line[tag.len()..].trim();
    let typed = after_type(rest);
    let named =
        NAMED_TAGS.contains(&name.as_str()) || matches!(name.as_str(), "throws" | "exception") && typed.is_none();
    let content = typed.unwrap_or(rest);
    if named {
        NAME_WORD.replace(content, "").into_owned()
    } else {
        content.to_owned()
    }
}

fn tags_have_content(lines: &[&str], fences: &HashSet<usize>) -> bool {
    let (mut inside_fence, mut counted) = (false, false);
    for (index, &line) in lines.iter().enumerate() {
        if fences.contains(&index) {
            inside_fence = !inside_fence;
        }
        let tag = if inside_fence { None } else { block_tag(line) };
        if let Some(tag) = tag {
            counted = !METADATA_TAGS.contains(&tag[1..].to_ascii_lowercase().as_str());
        }
        let content = tag.map_or_else(|| line.to_owned(), |tag| tag_content(line, tag));
        if counted
            && content
                .chars()
                .any(|character| character.is_ascii_alphanumeric() || character == '_')
        {
            return true;
        }
    }
    false
}

/// One entry of the `docComments` facts, as the rules read them.
pub fn comment(text: &str, line: usize, declared: &Declared, chain: &[String]) -> Value {
    let lines: Vec<&str> = text.split('\n').map(str::trim).collect();
    let fences = paired_fences(&lines);
    let mut qualified = chain.to_vec();
    qualified.push(declared.name.clone());
    let qualified = qualified.join(".");
    let qualifier = match &declared.parameters {
        Some(parameters) => format!("{qualified}({parameters})"),
        None => qualified,
    };
    let mut entry = Map::new();
    entry.insert("line".to_owned(), Value::from(line));
    entry.insert("name".to_owned(), Value::from(declared.name.clone()));
    entry.insert("qualifier".to_owned(), Value::from(qualifier));
    entry.insert("lines".to_owned(), Value::from(description_lines(&lines, &fences)));
    entry.insert("detailed".to_owned(), Value::from(tags_have_content(&lines, &fences)));
    if declared.is_type {
        entry.insert("kind".to_owned(), Value::from("type"));
    }
    Value::Object(entry)
}
