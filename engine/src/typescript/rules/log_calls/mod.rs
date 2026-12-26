//! The pino, bunyan and winston call rules: `no-interpolated-log-message` and `no-dropped-log-arguments`. Both
//! act only when the file's package lists one of these loggers (the `loggers` fact) and the receiver is followed
//! back to the factory that made it.
pub mod dropped;
mod formats;
pub mod interpolated;
mod origins;

use crate::typescript::rules::Context;
use crate::typescript::rules::security_values::unwrapped;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::{Node, Value};
use formats::Splat;
use origins::{LIBRARIES, Library, Logger, Origins, declared_logger};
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

type Visit = dyn Fn(&Origins, Node, &Logger, &str) -> Option<(u32, u32, String)>;

/// What a rule reports of a log call. The receiver's type is asked for only when a logger of that type would make the
/// rule report the call.
fn visited<'s>(
    origins: &Origins<'_, '_, 's>,
    call: Node<'s>,
    (present, text): (&[String], &str),
    visit: &Visit,
) -> Option<(u32, u32, String)> {
    let receiver = log_receiver(call)?;
    let is_present = |library: Library| present.iter().any(|name| name == library.name());
    if let Some(logger) = origins.written_logger(receiver) {
        return if is_present(logger.library) {
            visit(origins, call, &logger, text)
        } else {
            None
        };
    }
    let found = LIBRARIES.map(|library| {
        (
            library,
            visit(
                origins,
                call,
                &Logger {
                    library,
                    splat: Splat::Unknown,
                },
                text,
            ),
        )
    });
    if !found
        .iter()
        .any(|(library, found)| is_present(*library) && found.is_some())
    {
        return None;
    }
    let declared = declared_logger(origins.scopes, receiver)?;
    found
        .into_iter()
        .find(|(library, _)| *library == declared && is_present(declared))
        .and_then(|(_, found)| found)
}

/// `isObjectArgument`: an object literal, `new <Name>Error(...)`, or a value whose type is always an object.
fn is_object_argument(scopes: &Scopes, node: Node) -> bool {
    if node.is("ObjectExpression") {
        return true;
    }
    if !node.is("NewExpression") {
        return !is_plain_value(node) && scopes.ask(|types| types.is_always_object(node));
    }
    let callee = node.node("callee").filter(|callee| callee.is("Identifier"));
    callee
        .and_then(|callee| callee.name())
        .is_some_and(|name| ERROR_CLASS.is_match(&name))
}

/// `isPrimitiveArgument`: a literal other than a regular expression, a template, or a value whose type is always
/// text, a number or a boolean.
fn is_primitive_argument(scopes: &Scopes, node: Node) -> bool {
    is_plain_value(node) || scopes.ask(|types| types.is_always_primitive(node))
}

fn is_plain_value(node: Node) -> bool {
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
fn each_log_call(context: &mut Context, rule: &str, visit: &Visit) {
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
        let spreads = rule == dropped::RULE
            && call
                .nodes("arguments")
                .iter()
                .any(|argument| argument.is("SpreadElement"));
        if !spreads {
            found.extend(visited(&origins, call, (&present, text), visit));
        }
    }
    for (start, end, message) in found {
        context.report_range(rule, start, Some(end), message);
    }
}
