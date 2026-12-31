//! Where Java declares a variable: after a type, or as the untyped parameter of a lambda.
use crate::java::review::source::{At, Source};

fn is_reserved(text: &str) -> bool {
    matches!(
        text,
        "return"
            | "throw"
            | "new"
            | "else"
            | "case"
            | "yield"
            | "assert"
            | "break"
            | "continue"
            | "instanceof"
            | "import"
            | "package"
            | "extends"
            | "implements"
            | "throws"
            | "default"
            | "do"
            | "this"
            | "super"
            | "true"
            | "false"
            | "null"
            | "goto"
            | "class"
    )
}

fn is_name(source: &Source, index: At) -> bool {
    source.is_name(index) && !is_reserved(source.text(index))
}

/// The `<` of the type arguments that end at `last`, when nothing but type arguments stands between.
fn generic_start(source: &Source, last: At) -> Option<At> {
    let mut depth = 0;
    for index in (0..=last).rev() {
        match source.text(index) {
            ">" => depth += 1,
            "<" => depth -= 1,
            "." | "," | "?" | "&" | "[" | "]" | "@" | "extends" | "super" => {}
            _ if is_name(source, index) => {}
            _ => return None,
        }
        if source.text(index) == "<" && depth == 0 {
            return Some(index);
        }
    }
    None
}

fn without_array_marks(source: &Source, index: At) -> At {
    let mut last = index;
    loop {
        last -= match source.text(last) {
            "]" if source.text(last - 1) == "[" => 2,
            "..." => 1,
            _ => return last,
        };
    }
}

fn ends_type(source: &Source, index: At) -> bool {
    let end = without_array_marks(source, index);
    if source.text(end) == ">" {
        return generic_start(source, end).is_some_and(|start| is_name(source, start - 1));
    }
    is_name(source, end) && source.text(end - 1) != "@"
}

/// The token before the names, commas between them, that end at `from`.
fn list_start(source: &Source, from: At) -> At {
    let mut at = from;
    while source.text(at) == "," && is_name(source, at - 1) {
        at -= 2;
    }
    at
}

pub fn in_case_label(source: &Source, index: At) -> bool {
    source.text(list_start(source, index - 1)) == "case"
}

fn is_listed_lambda_param(source: &Source, index: At) -> bool {
    let open = list_start(source, index - 1);
    source.text(open) == "("
        && source.text(source.partner(open) + 1) == "->"
        && !is_name(source, open - 1)
        && source.text(open - 1) != ">"
}

fn is_lambda_param(source: &Source, index: At) -> bool {
    let before = source.text(index - 1);
    match source.text(index + 1) {
        "->" => matches!(before, "(" | "," | "=" | "return" | "?" | ":" | "->" | "{") && !in_case_label(source, index),
        "," | ")" => matches!(before, "(" | ",") && is_listed_lambda_param(source, index),
        _ => false,
    }
}

pub fn declares_at(source: &Source, index: At) -> bool {
    if !is_name(source, index) || source.text(index - 1) == "." {
        return false;
    }
    let ends = matches!(
        source.text(index + 1),
        "=" | ";" | "," | ":" | ")" | "->" | "&&" | "||" | "?"
    );
    (ends && ends_type(source, index - 1)) || is_lambda_param(source, index)
}
