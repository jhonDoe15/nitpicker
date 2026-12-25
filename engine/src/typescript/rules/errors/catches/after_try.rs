use super::super::silent::logs::Logs;
use super::super::silent::names::{last_name, member_name};
use super::super::silent::recovery::is_empty_value;
use super::handling::is_failure_return;
use super::shapes::unwrap;
use crate::typescript::rules::support::view::{Node, Value};

const STATUS_METHODS: [&str; 3] = ["status", "sendStatus", "code"];
const FIRST_ERROR_STATUS: f64 = 400.0;

fn only_logs(logs: &Logs, handler: Node) -> bool {
    let statements = handler.node("body").map(|body| body.nodes("body")).unwrap_or_default();
    statements.into_iter().all(|statement| {
        statement
            .node("expression")
            .map(bare)
            .is_some_and(|call| call.is("CallExpression") && logs.is_log(call))
    })
}

fn bare(value: Node) -> Node {
    let mut value = unwrap(value);
    loop {
        let wraps = match value.kind() {
            "AwaitExpression" => true,
            "UnaryExpression" => value.text("operator").as_deref() == Some("void"),
            "ChainExpression" => true,
            _ => false,
        };
        let key = if value.is("ChainExpression") {
            "expression"
        } else {
            "argument"
        };
        let Some(inner) = value.node(key).filter(|_| wraps) else {
            return value;
        };
        value = unwrap(inner);
    }
}

fn statement_after(statement: Node) -> Option<Node> {
    let parent = statement.parent()?;
    let siblings = match parent.kind() {
        "BlockStatement" | "Program" | "StaticBlock" => parent.nodes("body"),
        "SwitchCase" => parent.nodes("consequent"),
        _ => return None,
    };
    siblings.into_iter().skip_while(|sibling| *sibling != statement).nth(1)
}

fn first_number(call: Node) -> Option<f64> {
    let first = unwrap(*call.nodes("arguments").first()?);
    let negated = first.is("UnaryExpression") && first.text("operator").as_deref() == Some("-");
    let literal = if negated { first.node("argument")? } else { first };
    match literal.get("value") {
        Value::Number(number) => Some(if negated { -number } else { number }),
        _ => None,
    }
}

fn says_it_failed(object: Node) -> bool {
    let entries: Vec<(String, Node)> = object
        .nodes("properties")
        .into_iter()
        .filter_map(|property| {
            let key = property.node("key").and_then(|key| key.name())?.to_string();
            Some((key, property.node("value")?))
        })
        .collect();
    let verdict = |expected: bool| {
        entries.iter().any(|(key, value)| {
            ["ok", "success", "valid"].contains(&key.as_str()) && value.get("value") == Value::Bool(expected)
        })
    };
    let carries_an_error = entries
        .iter()
        .any(|(key, value)| key == "error" && !is_empty_value(*value));
    verdict(false) || (carries_an_error && !verdict(true))
}

fn rejects(call: Node) -> bool {
    let Some(callee) = call.node("callee").map(unwrap) else {
        return false;
    };
    let owner = callee.node("object").and_then(last_name);
    let name = if callee.is("Identifier") {
        callee.name().map(|name| name.to_string())
    } else {
        member_name(callee)
    };
    match name.as_deref() {
        Some("reject") => callee.is("Identifier") || owner.as_deref() == Some("Promise"),
        Some("exit") => owner.as_deref() == Some("process") && first_number(call).is_some_and(|code| code != 0.0),
        _ => false,
    }
}

fn answers_an_error(mut call: Node) -> bool {
    loop {
        let Some(callee) = call
            .node("callee")
            .map(unwrap)
            .filter(|callee| callee.is("MemberExpression"))
        else {
            return false;
        };
        let status = member_name(callee).is_some_and(|name| STATUS_METHODS.contains(&name.as_str()));
        if status && first_number(call).is_some_and(|code| code >= FIRST_ERROR_STATUS) {
            return true;
        }
        let Some(inner) = callee
            .node("object")
            .map(unwrap)
            .filter(|object| object.is("CallExpression"))
        else {
            return false;
        };
        call = inner;
    }
}

fn is_failure_answer(logs: &Logs, statement: Node) -> bool {
    let Some(value) = statement.node("argument").map(bare) else {
        return false;
    };
    match value.kind() {
        "CallExpression" => {
            rejects(value) || answers_an_error(value) || (!logs.is_log(value) && is_failure_return(statement))
        }
        "NewExpression" => value
            .node("callee")
            .and_then(last_name)
            .is_some_and(|name| name.ends_with("Error")),
        "ObjectExpression" => says_it_failed(value),
        _ => is_failure_return(statement),
    }
}

fn fails(logs: &Logs, statement: Node) -> bool {
    match statement.kind() {
        "ThrowStatement" => true,
        "ReturnStatement" => is_failure_answer(logs, statement),
        "ExpressionStatement" => statement
            .node("expression")
            .map(bare)
            .filter(|call| call.is("CallExpression"))
            .is_some_and(|call| rejects(call) || answers_an_error(call)),
        _ => false,
    }
}

pub fn falls_through_to_a_failure(logs: &Logs, handler: Node) -> bool {
    let Some(attempt) = handler.parent().filter(|attempt| attempt.node("finalizer").is_none()) else {
        return false;
    };
    only_logs(logs, handler) && statement_after(attempt).is_some_and(|next| fails(logs, next))
}
