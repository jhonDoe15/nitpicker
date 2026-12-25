//! Whether a callable only refuses to run: its body is one `throw` that says so.
use super::syntax::{T, expression, is_string_literal_like, own_text};
use crate::typescript::types::tables::kind as K;

const REFUSING_ERROR: &str = "NotImplementedError";
const REFUSING_MESSAGES: [&str; 5] = [
    "not implemented",
    "not supported",
    "not yet implemented",
    "not yet supported",
    "unsupported",
];

fn is_refusing_message(t: T, message: u32) -> bool {
    let is_text = is_string_literal_like(t.kind(message)) || t.kind(message) == K::TEMPLATE_EXPRESSION;
    let text = t.node_text(message).to_lowercase();
    is_text && REFUSING_MESSAGES.iter().any(|refusal| text.contains(refusal))
}

fn is_refusal(t: T, thrown: u32) -> bool {
    let class = Some(thrown)
        .filter(|thrown| t.kind(*thrown) == K::NEW_EXPRESSION)
        .and_then(|thrown| expression(t, thrown));
    match class
        .filter(|class| t.kind(*class) == K::IDENTIFIER)
        .map(|class| own_text(t, class))
        .as_deref()
    {
        Some(REFUSING_ERROR) => true,
        Some("Error") => t
            .listed(thrown, "arguments")
            .first()
            .is_some_and(|message| is_refusing_message(t, *message)),
        _ => false,
    }
}

pub fn refuses(t: T, callable: u32) -> bool {
    let Some(body) = t.children(callable).find(|child| t.kind(*child) == K::BLOCK) else {
        return false;
    };
    match t.listed(body, "statements")[..] {
        [only] => t.kind(only) == K::THROW_STATEMENT && expression(t, only).is_some_and(|thrown| is_refusal(t, thrown)),
        _ => false,
    }
}
