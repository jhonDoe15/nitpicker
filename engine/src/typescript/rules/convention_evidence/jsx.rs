//! The option of a formatting convention that the JSX of a file follows most often, or none for a tie: `double` or
//! `single` for the quotes of its attributes, `newLine` or `sameLine` for the bracket that closes a broken opening tag.
use crate::typescript::rules::support::view::View;
use std::cmp::Ordering;

const LINE_BREAKS: [char; 4] = ['\n', '\r', '\u{2028}', '\u{2029}'];

fn winner(first: (&str, usize), second: (&str, usize)) -> Vec<String> {
    match first.1.cmp(&second.1) {
        Ordering::Greater => vec![first.0.to_string()],
        Ordering::Less => vec![second.0.to_string()],
        Ordering::Equal => Vec::new(),
    }
}

/// Values that hold a quote are left out: Prettier picks the quotes of those by their text.
pub fn quotes(view: &View, text: &str) -> Vec<String> {
    let (mut double, mut single) = (0, 0);
    let values = view
        .of_kind("JSXAttribute")
        .filter_map(|attribute| attribute.node("value"));
    for value in values.filter(|value| value.is("Literal")) {
        let literal = &text[value.start() as usize..value.end() as usize];
        let held = literal.get(1..literal.len() - 1).unwrap_or_default();
        if held.contains(['"', '\'']) {
            continue;
        }
        if literal.starts_with('"') {
            double += 1;
        } else {
            single += 1;
        }
    }
    winner(("double", double), ("single", single))
}

pub fn brackets(view: &View, text: &str) -> Vec<String> {
    let (mut new_line, mut same_line) = (0, 0);
    for element in view.of_kind("JSXOpeningElement") {
        let attributes = element.nodes("attributes");
        let Some(last) = attributes.last().filter(|_| !element.flag("selfClosing")) else {
            continue;
        };
        let bracket = element.end() as usize - 1;
        if !text[element.start() as usize..bracket].contains(LINE_BREAKS) {
            continue;
        }
        if text[last.end() as usize..bracket].contains(LINE_BREAKS) {
            new_line += 1;
        } else {
            same_line += 1;
        }
    }
    winner(("newLine", new_line), ("sameLine", same_line))
}
