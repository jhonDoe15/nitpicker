//! The forms that the formatter keeps and Prettier prints in another way, found by fuzzing one against the other. A
//! script that holds one of them can only be judged by Prettier.
use regex::Regex;
use std::sync::LazyLock;

const OWN_DIRECTIVE: &str = "oxfmt-ignore";
const DECLARING: [&str; 4] = ["const", "let", "var", "export"];

/// Constraints on inferred types, long names of base types and commented parts of intersections.
static OTHER_FORM: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)\(infer |^\s*> extends \w+\.|&\n\s*/[*/]").expect("a pattern"));

/// The length a line of text has for Prettier's own line limit check in a union: its UTF-16 units.
fn length(text: &str) -> usize {
    if text.is_ascii() {
        text.len()
    } else {
        text.encode_utf16().count()
    }
}

pub fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

pub fn is_member(line: &str) -> bool {
    line.trim_start().starts_with("| ")
}

/// Whether the union whose first member is at `start` would fit on one line, where the formatter keeps it split.
fn joins_within(lines: &[&str], start: usize, width: usize) -> bool {
    let own = indent(lines[start]);
    let rest = &lines[start..];
    let end = rest.iter().position(|line| !is_member(line) || indent(line) != own);
    let members = &rest[..end.unwrap_or(rest.len())];
    let without_comment = |line: &&str| {
        let line = line.trim();
        length(line.find(" //").map_or(line, |comment| &line[..comment])) + 1
    };
    let joined = members.iter().map(without_comment).sum::<usize>() + own;
    let has_long_last = rest.get(members.len()).is_some_and(|line| indent(line) > own);
    !has_long_last && joined <= width + "| ".len() + 1
}

/// Whether the text holds a part that every match of `OTHER_FORM` has; most texts hold none.
fn may_have_other_form(text: &str) -> bool {
    ["(infer ", "> extends ", "&\n"].iter().any(|part| text.contains(part))
}

fn has_short_union(text: &str, width: usize) -> bool {
    if !text.contains("| ") {
        return false;
    }
    let lines: Vec<&str> = text.split('\n').collect();
    (0..lines.len()).any(|index| {
        let before = if index == 0 { "" } else { lines[index - 1] };
        is_member(lines[index])
            && !is_member(before)
            && indent(before) <= indent(lines[index])
            && joins_within(&lines, index, width)
    })
}

/// Markup as a value that no declaration on the same line holds, such as a class field's, and an expression in
/// parentheses after a comment.
fn has_inner_markup(text: &str) -> bool {
    text.contains("*/ (")
        || text.lines().any(|line| {
            let value = line.find('=').filter(|at| line[at + 1..].starts_with(" <"));
            let is_value = value.is_some_and(|at| line[..at].ends_with(' '));
            is_value && !DECLARING.contains(&line.split(|end: char| !is_word(end)).next().unwrap_or(""))
        })
}

fn is_word(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '_'
}

pub fn is_printed_apart(file: &str, text: &str, width: usize) -> bool {
    text.contains(OWN_DIRECTIVE)
        || has_short_union(text, width)
        || may_have_other_form(text) && OTHER_FORM.is_match(text)
        || (file.ends_with("sx") || file.ends_with("js")) && has_inner_markup(text)
}
