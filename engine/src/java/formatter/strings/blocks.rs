use super::{DELIMITER, Replacement};
use crate::java::formatter::input::newlines;
use crate::java::formatter::syntax::Node;

/// White space as `Character.isWhitespace` has it.
fn is_space(sign: char) -> bool {
    let is_kept = matches!(sign, '\u{85}' | '\u{a0}' | '\u{2007}' | '\u{202f}');
    matches!(sign, '\u{1c}'..='\u{1f}') || !is_kept && newlines::is_space(sign)
}

fn without_break(line: &str) -> &str {
    line.trim_end_matches(['\r', '\n'])
}

/// `String.stripIndent` for lines of which the last one is not blank.
fn without_indent<'t>(lines: &[&'t str]) -> Vec<&'t str> {
    let first = |line: &str| line.find(|sign| !is_space(sign));
    let indent = |line: &&str| first(line).map(|at| line[..at].chars().count());
    let common = lines.iter().filter_map(indent).min().unwrap_or(0);
    let cut = |line: &&'t str| {
        let start = line.char_indices().nth(common).map_or(line.len(), |(at, _)| at);
        line[start..].trim_end_matches(is_space)
    };
    lines.iter().map(cut).collect()
}

/// A text block, from the start of its first line, with its lines as far in as that one; nothing when it has a Unicode
/// escape, which counts as the sign it stands for.
pub fn indented(text: &str, node: &Node, separator: &str) -> Option<Replacement> {
    if text[node.start..node.end].contains("\\u") {
        return None;
    }
    let start = text[..node.start].rfind(['\r', '\n']).map_or(0, |at| at + 1);
    let lines: Vec<&str> = newlines::lines(&text[start..node.end])
        .into_iter()
        .map(without_break)
        .collect();
    let (first, rest) = lines.split_first()?;
    let stripped = without_indent(rest);
    let (last, inner) = stripped.split_last()?;
    let is_at_margin = rest.last()?.trim_end_matches(is_space).len() == last.len();
    let indent = first.chars().take_while(|sign| newlines::is_space(*sign)).count();
    let prefix = if is_at_margin {
        String::new()
    } else {
        " ".repeat(indent)
    };
    let mut found = format!("{prefix}{}", first.trim_start_matches(is_space));
    for line in inner {
        found.push_str(separator);
        if !line.is_empty() {
            found.push_str(&prefix);
            found.push_str(line);
        }
    }
    found.push_str(separator);
    found.push_str(&prefix);
    let content = last.strip_suffix(DELIMITER)?.trim_end_matches(is_space);
    if !content.trim_start_matches(is_space).is_empty() {
        found.push_str(&format!("{content}\\{separator}{prefix}"));
    }
    found.push_str(DELIMITER);
    Some(Replacement {
        start,
        end: node.end,
        text: found,
    })
}
