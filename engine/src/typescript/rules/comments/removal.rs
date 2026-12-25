//! The fix of `no-comments` (`fixes/comments/comment-removal.mts`): remove the comment, with its line when it stands
//! alone, its leading padding when it ends the line, or the spaces after it when it opens one, and a space in its
//! place when removing it would join two words or two operators. A comment inside JSX braces or spanning lines
//! in the middle of code is left alone.
use crate::typescript::rules::support::fixes::Edit;
use crate::typescript::rules::support::view::Node;
use crate::typescript::strings::is_space;

const BYTE_ORDER_MARK: &str = "\u{feff}";

fn is_blank(text: &str) -> bool {
    text.chars().all(is_space)
}

fn is_word(character: char) -> bool {
    character.is_ascii_alphanumeric() || matches!(character, '_' | '$')
}

fn is_operator(character: char) -> bool {
    "-+*/%<>=!&|^?.:".contains(character)
}

fn would_join(left: char, right: char) -> bool {
    (is_word(left) && is_word(right)) || (is_operator(left) && is_operator(right))
}

/// The deepest node whose range holds `at`, as ESLint's `getNodeByRangeIndex` finds it.
fn node_at(program: Node, at: u32) -> Option<Node> {
    let holds = |node: &Node| node.start() <= at && at < node.end();
    let mut found = Some(program).filter(holds)?;
    while let Some(child) = found.children().into_iter().find(holds) {
        found = child;
    }
    Some(found)
}

fn inside_jsx(program: Node, at: u32) -> bool {
    node_at(program, at).is_some_and(|node| node.is("JSXExpressionContainer") || node.is("JSXEmptyExpression"))
}

/// `removalRange`: the comment's whole line, its line break included, when nothing else is on it.
fn alone_on_line(text: &str, (start, end): (usize, usize)) -> Option<(usize, usize)> {
    let line_start = text[..start].rfind('\n').map_or(0, |at| at + 1);
    let newline = text[end..].find('\n').map(|at| at + end);
    let line_end = newline.unwrap_or(text.len());
    (is_blank(&text[line_start..start]) && is_blank(&text[end..line_end]))
        .then(|| (line_start, newline.map_or(text.len(), |at| at + 1)))
}

fn inline_removal(text: &str, (start, end): (usize, usize)) -> (usize, usize, &'static str) {
    let before = text[..start].chars().next_back();
    let after = text[end..].chars().next();
    if let (Some(before), Some(after)) = (before, after)
        && would_join(before, after)
    {
        return (start, end, " ");
    }
    if before.is_none_or(|before| matches!(before, '(' | '[' | '{') || is_space(before)) {
        let spaces = text[end..].len() - text[end..].trim_start_matches([' ', '\t']).len();
        return (start, end + spaces, "");
    }
    (start, end, "")
}

/// The edit that removes the comment at the bytes `start..end` of the file, with `value` its text between the
/// delimiters, or none where the JavaScript fix offers none.
pub fn removal(file_text: &str, program: Node, (start, end): (u32, u32), value: &str) -> Option<Edit> {
    if inside_jsx(program, start) {
        return None;
    }
    let base = if file_text.starts_with(BYTE_ORDER_MARK) {
        BYTE_ORDER_MARK.len()
    } else {
        0
    };
    let text = &file_text[base..];
    let range = (start as usize - base, end as usize - base);
    let edit = |(from, to, replacement): (usize, usize, &str)| {
        Some(Edit::replace((from + base) as u32, (to + base) as u32, replacement))
    };
    if let Some((from, to)) = alone_on_line(text, range) {
        return edit((from, to, ""));
    }
    let line_end = text[range.1..].find('\n').map_or(text.len(), |at| at + range.1);
    if is_blank(&text[range.1..line_end]) {
        let padding = text[..range.0].len() - text[..range.0].trim_end_matches([' ', '\t']).len();
        return edit((range.0 - padding, range.1, ""));
    }
    if value.contains(['\n', '\r', '\u{2028}', '\u{2029}']) {
        return None;
    }
    edit(inline_removal(text, range))
}
