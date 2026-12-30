//! How a message names the use of a variable.
use crate::java::review::source::{At, Source};

const MAX_SHOWN: usize = 40;

fn cut(text: String) -> String {
    match text.char_indices().nth(MAX_SHOWN) {
        Some((end, _)) => format!("{}...", &text[..end]),
        None => text,
    }
}

pub fn text(source: &Source, index: At) -> String {
    let name = source.text(index);
    match source.text(index + 1) {
        "[" => format!("{name}[...]"),
        "." if source.token(index + 2).is_some() => member(source, index),
        "!!" => format!("{name}!!"),
        _ => argument(source, index),
    }
}

fn member(source: &Source, index: At) -> String {
    let member = format!("{}.{}", source.text(index), source.text(index + 2));
    cut(if source.text(index + 3) != "(" {
        member
    } else if source.partner(index + 3) == index + 4 {
        format!("{member}()")
    } else {
        format!("{member}(...)")
    })
}

fn argument(source: &Source, index: At) -> String {
    let name = source.text(index);
    let open = source.opener(index);
    let callee = source.text(open - 1);
    if source.text(open) != "(" || open == 0 {
        name.to_string()
    } else if callee == "for" {
        format!("for (... : {name})")
    } else if source.is_name(open - 1) {
        cut(format!("{callee}(...)"))
    } else {
        cut(name.to_string())
    }
}
