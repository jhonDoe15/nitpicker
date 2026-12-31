//! The token view of a source file that line alignment compares: `shared/source-text` in the engine.
mod describe;
mod language;
mod layout;
mod scan;

pub use describe::{Line, Sides, moved_lines};
pub use language::Language;
pub use layout::{Kind, Token};

pub use crate::near::units::is_space;
use layout::{DEDENT, INDENT, NEWLINE};
use std::collections::HashSet;

const MAX_SOURCE_LENGTH: usize = 1_000_000;

pub fn trimmed(text: &str) -> &str {
    text.trim_matches(is_space)
}

pub fn tokens(text: &str, language: Language, comments: bool) -> Vec<Token> {
    let scanned = scan::source(text, language);
    let laid = match language {
        Language::Python => layout::python(scanned, &text.split('\n').collect::<Vec<_>>()),
        Language::Java => scanned,
        _ => layout::statements(scanned, language),
    };
    let mut dropped = dropped_commas(&laid, language);
    if language == Language::JavaScript {
        dropped.extend(arrow_parentheses(&laid));
    }
    if language == Language::Go {
        dropped.extend(go_formatter_tokens(&laid));
    }
    let kept = laid
        .into_iter()
        .enumerate()
        .filter(|(index, token)| !dropped.contains(index) && (comments || token.kind != Kind::Comment));
    kept.map(|(_, token)| token).collect()
}

pub fn lines(text: &str, language: Language) -> Option<Vec<Option<Line>>> {
    let units = match text.len() > MAX_SOURCE_LENGTH {
        true => text.encode_utf16().count(),
        false => text.len(),
    };
    (units <= MAX_SOURCE_LENGTH).then(|| describe::lines(&tokens(text, language, true), language))
}

pub fn formatted(text: &str, path: &str) -> String {
    let Some(language) = Language::of(path) else {
        return trimmed(text)
            .split(is_space)
            .filter(|word| !word.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
    };
    let found = tokens(trimmed(text), language, false);
    let body = found.iter().position(|token| token.inline_body);
    let header = body.map_or(found.len(), |at| at + 1);
    let words = found[..header].iter().map(|token| match token.text.as_str() {
        NEWLINE => "\n",
        other => other,
    });
    words.collect::<Vec<_>>().join(" ")
}

fn opens(token: &Token) -> bool {
    token.is_op(&["(", "[", "{"])
}

fn closes(token: &Token) -> bool {
    token.is_op(&[")", "]", "}"])
}

fn code_of(tokens: &[Token]) -> Vec<(usize, &Token)> {
    tokens
        .iter()
        .enumerate()
        .filter(|(_, token)| token.kind != Kind::Comment)
        .collect()
}

const PYTHON_KEYWORDS: [&str; 27] = [
    "and", "as", "assert", "async", "await", "case", "del", "elif", "else", "except", "for", "from", "global", "if",
    "import", "in", "is", "lambda", "match", "nonlocal", "not", "or", "raise", "return", "while", "with", "yield",
];

fn python_bracket(previous: Option<&Token>, opener: &str) -> &'static str {
    if opener == "{" {
        return "display";
    }
    let after_operand = previous.is_some_and(|token| {
        (token.kind == Kind::Word && !PYTHON_KEYWORDS.contains(&token.text.as_str()))
            || token.kind == Kind::Text
            || token.is_op(&[")", "]"])
    });
    match (opener, after_operand) {
        ("(", true) => "call",
        ("(", false) => "group",
        (_, true) => "subscript",
        _ => "display",
    }
}

fn dropped_commas(tokens: &[Token], language: Language) -> HashSet<usize> {
    let code = code_of(tokens);
    let mut brackets: Vec<&str> = Vec::new();
    let mut dropped = HashSet::new();
    for (at, (index, token)) in code.iter().enumerate() {
        let previous = at.checked_sub(1).map(|before| code[before].1);
        if opens(token) {
            brackets.push(python_bracket(previous, &token.text));
        }
        if closes(token) {
            brackets.pop();
        }
        let next = code.get(at + 1).map(|entry| entry.1);
        let closer = match next {
            Some(found) if found.text == NEWLINE => code.get(at + 2).map(|entry| entry.1),
            found => found,
        };
        if !token.is_op(&[","]) || !closer.is_some_and(closes) {
            continue;
        }
        let formatting = match language {
            Language::Python => matches!(brackets.last(), Some(&"call" | &"display")),
            _ => previous.is_some_and(|before| !opens(before) && !before.is_op(&[","])),
        };
        if formatting {
            dropped.insert(*index);
        }
    }
    dropped
}

fn arrow_parentheses(tokens: &[Token]) -> Vec<usize> {
    let arrows = tokens.windows(4).enumerate().filter(|(_, four)| {
        four[0].is_op(&["("]) && four[1].kind == Kind::Word && four[2].is_op(&[")"]) && four[3].is_op(&["=>"])
    });
    arrows.flat_map(|(index, _)| [index, index + 2]).collect()
}

fn go_formatter_tokens(tokens: &[Token]) -> Vec<usize> {
    let code = code_of(tokens);
    let mut open = Vec::new();
    let mut closers = std::collections::HashMap::new();
    for (at, (_, token)) in code.iter().enumerate() {
        if opens(token) {
            open.push(at);
        }
        if closes(token)
            && let Some(opener) = open.pop()
        {
            closers.insert(opener, at);
        }
    }
    let mut found: Vec<usize> = code
        .iter()
        .filter(|(_, token)| token.is_op(&[";"]))
        .map(|(index, _)| *index)
        .collect();
    for (at, (index, token)) in code.iter().enumerate() {
        let header = at.checked_sub(1).is_some_and(|before| {
            let previous = code[before].1;
            previous.kind == Kind::Word && ["if", "for", "switch"].contains(&previous.text.as_str())
        });
        if !header || !token.is_op(&["("]) {
            continue;
        }
        let Some(&closer) = closers.get(&at) else {
            continue;
        };
        if code.get(closer + 1).is_some_and(|after| after.1.is_op(&["{"])) {
            found.extend([*index, code[closer].0]);
        }
    }
    found
}

pub fn is_layout_marker(text: &str) -> bool {
    text == INDENT || text == DEDENT
}

#[cfg(test)]
mod tests {
    use super::{Language, formatted, lines};

    #[test]
    fn formatting_alone_does_not_change_the_text_of_a_line() {
        assert_eq!(
            formatted("const a = (b) => [1_000.50, c,];", "a.ts"),
            formatted("const a = b => [ 1000.5, c ]", "a.ts")
        );
        assert_eq!(formatted("if (a > b) {", "a.go"), formatted("if a > b {", "a.go"));
        assert_eq!(formatted("  plain   words ", "a.txt"), "plain words");
    }

    #[test]
    fn a_line_carries_the_scope_it_is_in() {
        let described = lines("class A:\n    def b():\n        return 1\n", Language::Python).expect("lines");
        let line = described[3].as_ref().expect("line");
        assert_eq!((line.level, line.scope.as_str()), (2, "class A\u{3}def b"));
    }
}
