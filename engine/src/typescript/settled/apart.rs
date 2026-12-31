//! The forms that the formatter keeps and Prettier prints in another way, found by fuzzing one against the other. A
//! script that holds one of them can only be judged by Prettier.
use regex::Regex;
use std::sync::LazyLock;

const OWN_DIRECTIVE: &str = "oxfmt-ignore";
const DECLARING: [&str; 4] = ["const", "let", "var", "export"];

/// Constraints on inferred types, long names of base types, commented parts of intersections and a comment between
/// `=` and an expression in parentheses.
static OTHER_FORM: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)\(infer |^\s*> extends \w+\.|&\n\s*/[*/]|=\n\s*(//.*|/\*.*\*/)\n\s*\(").expect("a pattern")
});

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
    let without_tail = |line: &&str| {
        let line = line.trim();
        let tail = [" //", " = "].iter().filter_map(|mark| line.find(mark)).min();
        length(tail.map_or(line, |start| &line[..start])) + 1
    };
    let joined = members.iter().map(without_tail).sum::<usize>() + own;
    let is_initialized = members.last().is_some_and(|line| line.contains(" = "));
    let has_long_last = !is_initialized && rest.get(members.len()).is_some_and(|line| indent(line) > own);
    !has_long_last && joined <= width + "| ".len() + 1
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

pub fn is_printed_apart(file: &str, written: &str, width: usize) -> bool {
    let text = &written.replace("\r\n", "\n").replace('\r', "\n");
    text.contains(OWN_DIRECTIVE)
        || has_short_union(text, width)
        || OTHER_FORM.is_match(text)
        || (file.ends_with("sx") || file.ends_with("js")) && has_inner_markup(text)
}

#[cfg(test)]
mod tests {
    use super::is_printed_apart;

    #[test]
    fn a_split_union_before_a_broken_value_is_apart() {
        let text = "  let groups:\n    | Iterable<Group>\n    | AsyncIterable<Group> = client.getGroups(\n      \
                    top,\n    );\n";
        assert!(is_printed_apart("a.ts", text, 80));
        assert!(!is_printed_apart(
            "a.ts",
            "type A =\n  | {\n      a: 1;\n    }\n  | {\n      b: 2;\n    };\n",
            80
        ));
    }

    #[test]
    fn the_forms_are_found_with_any_line_end() {
        for end in ["\r\n", "\r"] {
            let text = format!("let a:{end}  | string{end}  | null;{end}");
            assert!(is_printed_apart("a.ts", &text, 20), "{text:?}");
            let text = format!("type A = B &{end}  // c{end}  C;{end}");
            assert!(is_printed_apart("a.ts", &text, 80), "{text:?}");
        }
    }

    #[test]
    fn a_comment_between_the_equals_sign_and_a_parenthesis_is_apart() {
        for comment in ["// c", "/* c */"] {
            let text = format!("const name =\n  {comment}\n  (value as Type)?.name;\n");
            assert!(is_printed_apart("a.ts", &text, 80), "{text}");
        }
        assert!(!is_printed_apart("a.ts", "const name =\n  // c\n  value?.name;\n", 80));
    }
}
