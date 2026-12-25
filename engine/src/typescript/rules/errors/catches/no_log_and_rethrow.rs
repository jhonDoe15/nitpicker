use super::shapes::{caught_references, log_level, unwrap};
use crate::typescript::rules::Context;
use crate::typescript::rules::support::view::Node;

const MESSAGE: &str = "This catch logs the failure and then throws it, so one failure is reported twice: here and again where it is finally handled, and the log shows an error even when a caller handles it on purpose. Log it once: throw with the cause and let the handler that deals with it log it, or log it here and handle it (a fallback or an error response) without throwing. A debug or trace log is fine.";
const FAILURE_LEVELS: [&str; 3] = ["warn", "error", "fatal"];

fn logged_call(statement: Node) -> Option<Node> {
    if !statement.is("ExpressionStatement") {
        return None;
    }
    let expression = unwrap(statement.node("expression")?);
    let call = if expression.is("AwaitExpression") {
        unwrap(expression.node("argument")?)
    } else {
        expression
    };
    let level = if call.is("CallExpression") {
        log_level(call)
    } else {
        None
    };
    level
        .filter(|level| FAILURE_LEVELS.contains(&level.as_str()))
        .map(|_| call)
}

fn is_caught(node: Node, references: &[Node]) -> bool {
    references.contains(&unwrap(node))
}

fn carries_cause(property: Node, references: &[Node]) -> bool {
    let Some(key) = property.node("key") else { return false };
    let named = if key.is("Identifier") {
        key.name().as_deref() == Some("cause")
    } else {
        key.is("Literal") && key.text("value").as_deref() == Some("cause")
    };
    property.is("Property")
        && !property.flag("computed")
        && named
        && property.node("value").is_some_and(|value| is_caught(value, references))
}

fn wraps_caught(argument: Node, references: &[Node]) -> bool {
    let value = unwrap(argument);
    references.contains(&value)
        || (value.is("ObjectExpression")
            && value
                .nodes("properties")
                .into_iter()
                .any(|property| carries_cause(property, references)))
}

fn rethrows(statement: Node, references: &[Node]) -> bool {
    if !statement.is("ThrowStatement") {
        return false;
    }
    let Some(argument) = statement.node("argument") else {
        return false;
    };
    let thrown = unwrap(argument);
    if thrown.is("NewExpression") || thrown.is("CallExpression") {
        return thrown
            .nodes("arguments")
            .into_iter()
            .any(|argument| wraps_caught(argument, references));
    }
    references.contains(&thrown)
}

fn mentions_caught(call: Node, references: &[Node]) -> bool {
    references
        .iter()
        .any(|reference| reference.start() >= call.start() && reference.end() <= call.end())
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let mut found: Vec<(u32, u32)> = Vec::new();
    for handler in view.nodes().filter(|node| node.is("CatchClause")) {
        let references = caught_references(scopes, handler);
        let statements = handler.node("body").map(|body| body.nodes("body")).unwrap_or_default();
        let call = statements.iter().enumerate().find_map(|(index, statement)| {
            let call = logged_call(*statement)?;
            (mentions_caught(call, &references)
                && statements[index + 1..]
                    .iter()
                    .any(|later| rethrows(*later, &references)))
            .then_some(call)
        });
        if let Some(call) = call {
            found.push((call.start(), call.end()));
        }
    }
    for (start, end) in found {
        context.report_range("no-log-and-rethrow", start, Some(end), MESSAGE.to_string());
    }
}
