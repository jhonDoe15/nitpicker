//! `no-interpolated-log-message`: a log message built from runtime values with a template or `+`.
use super::origins::{Library, Logger, Origins};
use super::{each_log_call, is_object_argument, is_string_literal};
use crate::typescript::rules::Context;
use crate::typescript::rules::security_values::unwrapped;
use crate::typescript::rules::support::view::Node;

pub const RULE: &str = "no-interpolated-log-message";
const STRUCTURED_FIELDS: &str = "The {library} message is built from runtime values, so every message differs and the values cannot be searched. Pass them as fields and keep the message constant: log.info({ orderId }, 'loaded order').";
const TRAILING_FIELDS: &str = "The winston message is built from runtime values, so every message differs and the values cannot be searched. Pass them as metadata and keep the message constant: logger.info('loaded order', { orderId }).";

fn is_concatenation(node: Node) -> bool {
    node.is("BinaryExpression") && node.text("operator").as_deref() == Some("+")
}

/// `staticParts`: the pieces a text is made of, none for a literal, unknown for anything else.
fn static_parts(node: Node) -> Option<Vec<Node>> {
    let inner = unwrapped(node);
    if inner.is("TemplateLiteral") {
        return Some(inner.nodes("expressions"));
    }
    if is_concatenation(inner) {
        return Some(inner.node("left").into_iter().chain(inner.node("right")).collect());
    }
    inner.is("Literal").then(Vec::new)
}

fn is_static(node: Node) -> bool {
    let mut pending = vec![node];
    let mut index = 0;
    while index < pending.len() {
        let Some(next) = static_parts(pending[index]) else {
            return false;
        };
        pending.extend(next);
        index += 1;
    }
    true
}

fn is_built(node: Node) -> bool {
    let inner = unwrapped(node);
    (inner.is("TemplateLiteral") || is_concatenation(inner)) && !is_static(inner)
}

fn is_textual(node: Node) -> bool {
    let inner = unwrapped(node);
    inner.is("TemplateLiteral") || is_string_literal(inner) || is_concatenation(inner)
}

fn visit(_origins: &Origins, call: Node, logger: Logger, _text: &str) -> Option<(u32, u32, String)> {
    let arguments = call.list("arguments");
    let first = arguments.first().copied().flatten()?;
    let structured = logger.library != Library::Winston && (is_object_argument(first) || !is_textual(first));
    let message = if structured {
        arguments.get(1).copied().flatten()
    } else {
        Some(first)
    };
    let message = message.filter(|message| !message.is("SpreadElement") && is_built(*message))?;
    let text = if logger.library == Library::Winston {
        TRAILING_FIELDS.to_string()
    } else {
        STRUCTURED_FIELDS.replace("{library}", logger.library.name())
    };
    Some((message.start(), message.end(), text))
}

pub fn check(context: &mut Context) {
    each_log_call(context, RULE, &visit);
}
