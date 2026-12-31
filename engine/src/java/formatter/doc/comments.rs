use crate::java::formatter::input::{Input, Kind, newlines};
use crate::java::formatter::{Options, Release, javadoc};
use regex::Regex;
use std::sync::LazyLock;

/// The palantir-java-format release that repeats all slashes of a comment on the lines it is broken into.
const KEPT_SLASHES: Release = (2, 91);

/// `/*name=*/` for a comment that names a parameter and has white space inside.
fn parameter(input: &Input, tok: usize) -> Option<String> {
    static SHAPE: LazyLock<Regex> = LazyLock::new(|| {
        let space = r"[ \t\n\x0B\x0C\r]*";
        let start = r"\p{L}\p{Nl}\p{Sc}\p{Pc}";
        let name = format!(r"(?P<name>[{start}][{start}\p{{Nd}}\p{{Mn}}\p{{Mc}}]*(?:\.\.\.)?)");
        Regex::new(&format!(r"^/\*{space}{name}{space}={space}\*/$")).expect("pattern")
    });
    if input.toks[tok].kind != Kind::BlockComment {
        return None;
    }
    let found = SHAPE.captures(input.of(tok))?;
    Some(format!("/* {}= */", &found["name"]))
}

/// The comment of a parameter as google-java-format writes it; palantir-java-format leaves it.
fn named(input: &Input, tok: usize, options: &Options) -> Option<String> {
    (!options.is_palantir).then(|| parameter(input, tok)).flatten()
}

/// The comment as it stands in a line with other code.
pub fn flat(input: &Input, tok: usize, options: &Options) -> String {
    let text = input.of(tok);
    match input.toks[tok].kind {
        Kind::LineComment if !text.starts_with("// ") => format!("// {}", &text[2..]),
        _ => named(input, tok, options).unwrap_or_else(|| text.to_string()),
    }
}

/// The comment as it is laid out from a column.
pub fn rewritten(input: &Input, tok: usize, column: usize, options: &Options) -> String {
    let text = input.of(tok);
    match input.toks[tok].kind {
        Kind::LineComment => line_comment(newlines::lines(text)[0], column, options),
        Kind::BlockComment => {
            let own = (options.javadoc && input.is_javadoc(tok)).then(|| javadoc::formatted(text, column));
            let text = own.as_deref().unwrap_or(text);
            let trimmed = newlines::lines(text)
                .into_iter()
                .map(|line| line.trim_end_matches(newlines::is_space));
            let lines: Vec<&str> = trimmed.collect();
            named(input, tok, options).unwrap_or_else(|| match is_shaped_like_javadoc(&lines) {
                true => indented_javadoc(&lines, column),
                false => shifted(&lines, column),
            })
        }
        _ => text.to_string(),
    }
}

fn spaced(line: &str) -> String {
    let slashes = line.len() - line.trim_start_matches('/').len();
    let rest = &line[slashes..];
    static KEPT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^(?:noinspection|\$NON-NLS-[0-9]+\$)").expect("pattern"));
    let is_open = rest.starts_with(|first: char| !matches!(first, ' ' | '\t'..='\r'));
    if is_open && !KEPT.is_match(rest) {
        format!("{} {rest}", &line[..slashes])
    } else {
        line.to_string()
    }
}

fn line_comment(line: &str, column: usize, options: &Options) -> String {
    let mut line = spaced(line.trim_matches(newlines::is_space));
    if line.starts_with("// MOE:") {
        return line;
    }
    let width = options.width;
    let slashes = match options.release >= KEPT_SLASHES {
        true => line.len() - line.trim_start_matches('/').len(),
        false => 2,
    };
    let mut lines = Vec::new();
    while newlines::width(&line) + column > width {
        let units: Vec<u16> = line.encode_utf16().collect();
        let is_blank = |unit: u16| char::from_u32(u32::from(unit)).is_some_and(newlines::is_space);
        let Some(at) = (slashes + 1..=width.saturating_sub(column))
            .rev()
            .find(|at| is_blank(units[*at]))
        else {
            break;
        };
        lines.push(String::from_utf16_lossy(&units[..at]));
        line = format!("{}{}", "/".repeat(slashes), String::from_utf16_lossy(&units[at..]));
    }
    lines.push(line);
    let trimmed: Vec<&str> = lines.iter().map(|line| newlines::trim(line)).collect();
    trimmed.join(&format!("\n{}", " ".repeat(column)))
}

fn is_shaped_like_javadoc(lines: &[&str]) -> bool {
    let first = newlines::trim(lines[0]);
    first.starts_with("/**") || lines[1..].iter().all(|line| newlines::trim(line).starts_with('*'))
}

fn indented_javadoc(lines: &[&str], column: usize) -> String {
    let mut text = newlines::trim(lines[0]).to_string();
    for line in &lines[1..] {
        let line = newlines::trim(line);
        text.push('\n');
        text.push_str(&" ".repeat(column + 1));
        if !line.starts_with('*') {
            text.push_str("* ");
        }
        text.push_str(line);
    }
    text
}

/// Moves the lines to the column and keeps how they stand to each other.
fn shifted(lines: &[&str], column: usize) -> String {
    let own_column = |line: &&str| line.find(|character| !newlines::is_space(character));
    let start = lines[1..].iter().filter_map(own_column).min();
    let mut text = lines[0].to_string();
    for line in &lines[1..] {
        text.push('\n');
        text.push_str(&" ".repeat(column));
        text.push_str(start.and_then(|start| line.get(start..)).unwrap_or(line));
    }
    text
}
