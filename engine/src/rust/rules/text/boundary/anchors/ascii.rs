use crate::rust::rules::support::View;

fn quoted(text: &str, quote: char) -> Option<&str> {
    text.strip_prefix(quote)?.strip_suffix(quote)
}

fn character(text: &str) -> bool {
    let escaped = |inner: &str| matches!(inner, "\\n" | "\\r" | "\\t" | "\\0" | "\\\\" | "\\'" | "\\\"");
    let literal = quoted(text.strip_prefix('b').unwrap_or(text), '\'');
    literal.is_some_and(|inner| escaped(inner) || (inner.len() == 1 && inner.is_ascii()))
}

/// The parts between the separators that stand in no quotes and no brackets.
pub fn split(text: &str, separator: char) -> Vec<&str> {
    let (mut parts, mut start, mut depth) = (Vec::new(), 0, 0);
    let (mut quoted, mut escaped) = (false, false);
    for (at, letter) in text.char_indices() {
        match letter {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '\'' => quoted = !quoted,
            _ if quoted => {}
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            _ if letter == separator && depth == 0 => {
                parts.push(text[start..at].trim());
                start = at + 1;
            }
            _ => {}
        }
    }
    parts.push(text[start..].trim());
    parts
}

/// How many ASCII bytes a literal or a pattern of characters stands for, inside `Some(..)` too.
pub fn matched_width(written: &str) -> Option<usize> {
    let inner = written.strip_prefix("Some(").and_then(|rest| rest.strip_suffix(')'));
    let plain = inner.unwrap_or(written).trim();
    if alternatives(plain) { Some(1) } else { width(plain) }
}

/// How many ASCII characters the inside of a string literal stands for.
fn letters(inner: &str) -> Option<usize> {
    let (mut count, mut rest) = (0, inner.chars());
    while let Some(letter) = rest.next() {
        let known = letter != '\\' || matches!(rest.next(), Some('n' | 'r' | 't' | '0' | '\\' | '\'' | '"'));
        if !known || !letter.is_ascii() {
            return None;
        }
        count += 1;
    }
    (count > 0).then_some(count)
}

pub fn width(text: &str) -> Option<usize> {
    let text = text.trim().trim_start_matches('&');
    if character(text) {
        return Some(1);
    }
    if let Some(inner) = quoted(text.strip_prefix('b').unwrap_or(text), '"') {
        return letters(inner);
    }
    let listed = text.strip_prefix('[')?.strip_suffix(']')?;
    let items: Vec<&str> = split(listed, ',').into_iter().filter(|item| !item.is_empty()).collect();
    (!items.is_empty() && items.into_iter().all(character)).then_some(1)
}

pub fn tests(view: &View, condition: u32, element: &str) -> bool {
    let is_element = |node: u32| view.text(node).trim_start_matches('*') == element;
    match view.kind(condition) {
        "parenthesized_expression" | "block" => {
            let inner = view.children(condition);
            inner.len() == 1 && tests(view, inner[0], element)
        }
        "binary_expression" => {
            let (Some(left), Some(right)) = (view.field(condition, "left"), view.field(condition, "right")) else {
                return false;
            };
            match view.marks(condition) {
                "&&" => tests(view, left, element) || tests(view, right, element),
                "||" => tests(view, left, element) && tests(view, right, element),
                "==" => [(left, right), (right, left)]
                    .into_iter()
                    .any(|(on, literal)| is_element(on) && character(view.text(literal))),
                _ => false,
            }
        }
        "macro_invocation" => matched(view.text(condition), element),
        _ => false,
    }
}

fn matched(text: &str, element: &str) -> bool {
    let inner = text.strip_prefix("matches!(").and_then(|rest| rest.strip_suffix(')'));
    let parts = inner.and_then(|inner| inner.split_once(','));
    parts.is_some_and(|(on, pattern)| {
        on.trim().trim_start_matches('*') == element && alternatives(pattern.trim().trim_end_matches(','))
    })
}

pub fn alternatives(pattern: &str) -> bool {
    split(pattern, '|').into_iter().all(character)
}

/// The text of a pattern without the `if` guard of its arm.
pub fn unguarded<'f>(view: &View<'f>, pattern: u32) -> &'f str {
    let whole = view.text(pattern);
    let guard = view
        .field(pattern, "condition")
        .filter(|_| view.kind(pattern) == "match_pattern");
    let guard = guard
        .map(|guard| view.text(guard))
        .and_then(|guard| whole.strip_suffix(guard));
    guard
        .and_then(|before| before.trim_end().strip_suffix("if"))
        .unwrap_or(whole)
        .trim()
}
