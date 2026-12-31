//! Whether a body leaves a counter as it is.
use crate::java::review::source::{At, Source, Span};
use crate::java::tokens::Kind;

const WRITE_TOKENS: At = 4;
const COMPOUND: [&str; 12] = ["", "-", "+", "*", "/", "%", "&", "|", "^", "<<", ">>", ">>>"];

/// Whether what follows a name assigns to it, steps it or makes it the parameter of a lambda.
fn is_write(after: &str) -> bool {
    let assigns = COMPOUND.iter().any(|operator| {
        after
            .strip_prefix(operator)
            .and_then(|rest| rest.strip_prefix('='))
            .is_some_and(|rest| !rest.starts_with('='))
    });
    assigns || ["++", "--", "->"].iter().any(|write| after.starts_with(write))
}

fn is_written(source: &Source, index: At) -> bool {
    let before = source.text(index - 1);
    let named_argument = source.kotlin && source.text(index + 1) == "=" && matches!(before, "(" | ",");
    let after = source.joined(Span::new(index + 1, index + 1 + WRITE_TOKENS));
    !named_argument && (is_write(&after) || matches!(before, "++" | "--"))
}

fn is_lambda_parameter(source: &Source, index: At, opener: At) -> bool {
    if source.text(opener) == "(" {
        return source.text(source.partner(opener) + 1) == "->";
    }
    let Some(arrow) = source.find(index + 1, |text| text == "->") else {
        return false;
    };
    source.slice(Span::new(opener + 1, arrow)).iter().all(|token| {
        token.kind == Kind::Identifier || matches!(token.text, "," | ":" | "(" | ")" | "<" | ">" | "?" | "." | "*")
    })
}

fn precedes_value(text: &str) -> bool {
    matches!(
        text,
        "return" | "throw" | "case" | "else" | "do" | "yield" | "assert" | "in" | "is" | "when"
    )
}

fn binds(text: &str) -> bool {
    matches!(text, "val" | "var" | "for")
}

fn is_declared(source: &Source, index: At) -> bool {
    let opener = source.opener(index);
    let before = source.text(index - 1);
    let typed = !source.kotlin && source.is_name(index - 1) && !precedes_value(before);
    let listed = source.kotlin && source.text(opener) == "(" && binds(source.text(opener - 1));
    typed || binds(before) || listed || is_lambda_parameter(source, index, opener)
}

pub fn is_steady(source: &Source, body: Span, counter: &str) -> bool {
    !(body.from..body.to).any(|index| {
        source.text(index) == counter
            && source.text(index - 1) != "."
            && (is_written(source, index) || is_declared(source, index))
    })
}
