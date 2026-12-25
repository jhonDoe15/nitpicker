//! `no-use-after-await-when-disposed`: an async method of a disposable class that fires an event or starts a
//! resource after an `await` without checking the disposed flag. Ported from
//! `no-use-after-await-when-disposed.mts`.
use super::flags::{flags_set_by_teardown, method_name, nodes_of};
use super::uses::{Kind, unguarded_uses};
use crate::typescript::rules::Context;
use crate::typescript::rules::support::view::Node;
use std::borrow::Cow;

const RULE: &str = "no-use-after-await-when-disposed";

fn async_body(member: Node) -> Option<Node> {
    if !matches!(member.kind(), "MethodDefinition" | "PropertyDefinition") {
        return None;
    }
    member
        .node("value")
        .filter(|value| matches!(value.kind(), "FunctionExpression" | "ArrowFunctionExpression") && value.flag("async"))
}

fn called_from_constructor(body: &[Node]) -> Vec<String> {
    let Some(constructor) = body
        .iter()
        .find(|member| method_name(**member).as_deref() == Some("constructor"))
    else {
        return Vec::new();
    };
    let Some(value) = constructor.node("value").filter(|_| constructor.is("MethodDefinition")) else {
        return Vec::new();
    };
    nodes_of(value)
        .into_iter()
        .filter(|node| {
            node.is("MemberExpression") && node.node("object").is_some_and(|object| object.is("ThisExpression"))
        })
        .filter_map(|node| {
            node.node("property")
                .filter(|property| property.is("Identifier"))?
                .name()
                .map(Cow::into_owned)
        })
        .collect()
}

fn check_class(class_body: Node, found: &mut Vec<(u32, u32, String)>) {
    let body = class_body.nodes("body");
    let flags = flags_set_by_teardown(&body);
    let Some(flag) = flags.first() else { return };
    let skipped = called_from_constructor(&body);
    for member in &body {
        let (Some(method), Some(name)) = (async_body(*member), method_name(*member)) else {
            continue;
        };
        if skipped.contains(&name) {
            continue;
        }
        let Some(used) = unguarded_uses(method, &flags).into_iter().next() else {
            continue;
        };
        let kind = if used.kind == Kind::Event {
            "fires an event"
        } else {
            "starts a timer or process"
        };
        let message = format!(
            "This async method of a class with `{flag}` {kind} after an `await` without checking it, so it can run on an object disposed while it waited. Check `if (this.{flag}) return;` after the await, before this use. An exception fits only when dispose waits for the method."
        );
        found.push((used.node.start(), used.node.end(), message));
    }
}

pub fn check(context: &mut Context) {
    let Some((view, _)) = context.estree else { return };
    let mut found = Vec::new();
    for node in view.nodes().filter(|node| node.is("ClassBody")) {
        check_class(node, &mut found);
    }
    for (start, end, message) in found {
        context.report_range(RULE, start, Some(end), message);
    }
}
