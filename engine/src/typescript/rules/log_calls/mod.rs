//! The pino, bunyan and winston call rules: `no-interpolated-log-message` and `no-dropped-log-arguments`. Both
//! act only when the file's package lists one of these loggers (the `loggers` fact) and the receiver is followed
//! back to the factory that made it.
pub mod dropped;
mod formats;
pub mod interpolated;
mod origins;

use crate::typescript::rules::Context;
use crate::typescript::rules::security_values::unwrapped;
use crate::typescript::rules::support::view::{Node, Value};
use origins::{Logger, Origins};
use regex::Regex;
use std::sync::LazyLock;

const LOG_METHODS: [&str; 6] = ["trace", "debug", "info", "warn", "error", "fatal"];

static ERROR_CLASS: LazyLock<Regex> = LazyLock::new(|| Regex::new("Error$").expect("pattern"));

/// The loggers the file's package lists, from the `<rule>.loggers` fact: none when it lists no pino, bunyan or
/// winston.
fn present(context: &Context, rule: &str) -> Vec<String> {
    let listed = context.setting(&format!("{rule}.loggers")).unwrap_or("[]");
    serde_json::from_str(listed).unwrap_or_default()
}

/// `logReceiver`: the object of a `.trace/.debug/.info/.warn/.error/.fatal(...)` call.
fn log_receiver(call: Node) -> Option<Node> {
    let callee = unwrapped(call.node("callee")?);
    let property = callee
        .node("property")
        .filter(|property| callee.is("MemberExpression") && !callee.flag("computed") && property.is("Identifier"))?;
    LOG_METHODS
        .contains(&property.name()?.as_ref())
        .then(|| callee.node("object"))
        .flatten()
}

fn present_logger<'s>(origins: &Origins<'_, '_, 's>, receiver: Option<Node<'s>>, present: &[String]) -> Option<Logger> {
    let logger = origins.logger_of(receiver?)?;
    present
        .iter()
        .any(|name| name == logger.library.name())
        .then_some(logger)
}

/// `isObjectArgument` without types: an object literal, or `new <Name>Error(...)`.
fn is_object_argument(node: Node) -> bool {
    if node.is("ObjectExpression") {
        return true;
    }
    let callee = node
        .node("callee")
        .filter(|callee| node.is("NewExpression") && callee.is("Identifier"));
    callee
        .and_then(|callee| callee.name())
        .is_some_and(|name| ERROR_CLASS.is_match(&name))
}

/// `isPrimitiveArgument` without types: a literal other than a regular expression, or a template.
fn is_primitive_argument(node: Node) -> bool {
    (node.is("Literal") && !node.has("regex")) || node.is("TemplateLiteral")
}

/// `literalText`: a string literal or a template without placeholders.
fn message_text(node: Option<Node>) -> Option<String> {
    crate::typescript::rules::security_values::string_value(node)
}

fn is_string_literal(node: Node) -> bool {
    node.is("Literal") && matches!(node.get("value"), Value::Text(..))
}

/// Runs `visit` on each log call of a present logger, then reports what it returned.
fn each_log_call(
    context: &mut Context,
    rule: &str,
    visit: &dyn Fn(&Origins, Node, Logger, &str) -> Option<(u32, u32, String)>,
) {
    let Some((view, scopes)) = context.estree else { return };
    let present = present(context, rule);
    if !present
        .iter()
        .any(|name| matches!(name.as_str(), "pino" | "bunyan" | "winston"))
    {
        return;
    }
    let text = context.file.text;
    let origins = Origins::of(scopes, view.program());
    let mut found = Vec::new();
    for call in view.nodes().filter(|node| node.is("CallExpression")) {
        let receiver = if rule == dropped::RULE
            && call
                .nodes("arguments")
                .iter()
                .any(|argument| argument.is("SpreadElement"))
        {
            None
        } else {
            log_receiver(call)
        };
        if let Some(logger) = present_logger(&origins, receiver, &present) {
            found.extend(visit(&origins, call, logger, text));
        }
    }
    for (start, end, message) in found {
        context.report_range(rule, start, Some(end), message);
    }
}
