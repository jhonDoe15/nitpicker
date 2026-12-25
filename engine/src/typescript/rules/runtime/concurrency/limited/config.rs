//! `config-values.mts`: a value read from the configuration or the environment, which someone writes by hand.
use crate::typescript::rules::fan_out::resolve::{Env, member_name, name_of, skipped};
use crate::typescript::rules::support::scope::DefKind;
use crate::typescript::rules::support::view::Node;

const CONFIG_NAMES: [&str; 3] = ["config", "configuration", "configService"];
const TEXT_STEPS: [&str; 6] = ["split", "trim", "replace", "replaceAll", "toLowerCase", "toUpperCase"];
const MAX_STEPS: usize = 12;

fn is_named(node: Option<Node>, name: &str) -> bool {
    node.is_some_and(|node| node.is("Identifier") && node.name().as_deref() == Some(name))
}

fn is_config_object(node: Node) -> bool {
    if node.is("MemberExpression") {
        let name = member_name(node).unwrap_or_default();
        return CONFIG_NAMES.contains(&name.as_str()) || (name == "env" && is_named(node.node("object"), "process"));
    }
    node.is("Identifier") && name_of(Some(node)).is_some_and(|name| CONFIG_NAMES.contains(&name.as_str()))
}

fn is_read(name: &str) -> bool {
    name.strip_prefix("get")
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(|first: char| first.is_ascii_uppercase()))
}

fn is_config_call(env: &Env, call: Node, left: usize) -> bool {
    let Some(callee) = call.node("callee").filter(|callee| callee.is("MemberExpression")) else {
        return false;
    };
    let (object, name) = (callee.node("object"), member_name(callee).unwrap_or_default());
    if is_named(object, "JSON") && name == "parse" {
        return call
            .nodes("arguments")
            .first()
            .is_none_or(|text| reads_config(env, *text, left));
    }
    let Some(owner) = object.map(skipped) else { return false };
    let read = owner.is("CallExpression") && is_read(&name);
    is_config_object(owner) || ((read || TEXT_STEPS.contains(&name.as_str())) && reads_config(env, owner, left))
}

fn is_config_name(env: &Env, node: Node, left: usize) -> bool {
    let Some(resolved) = env.resolve_constant(Some(node)) else {
        return false;
    };
    if resolved != node {
        return reads_config(env, resolved, left);
    }
    let Some(definition) = env
        .first_def(node)
        .filter(|definition| definition.kind == DefKind::Variable)
    else {
        return false;
    };
    let taken_apart = definition.node.node("id").is_some_and(|id| id.is("ObjectPattern"));
    definition
        .node
        .node("init")
        .is_some_and(|init| taken_apart && reads_config(env, init, left))
}

fn reads_config(env: &Env, node: Node, left: usize) -> bool {
    let Some(left) = left.checked_sub(1) else { return false };
    let target = skipped(node);
    if is_config_object(target) {
        return true;
    }
    match target.kind() {
        "MemberExpression" => target
            .node("object")
            .is_some_and(|object| reads_config(env, object, left)),
        "CallExpression" => is_config_call(env, target, left),
        "LogicalExpression" => {
            let operands = [target.node("left"), target.node("right")];
            target.text("operator").as_deref() != Some("&&")
                && operands
                    .into_iter()
                    .flatten()
                    .all(|operand| reads_config(env, operand, left))
        }
        "Identifier" => is_config_name(env, target, left),
        kind => kind == "Literal",
    }
}

/// `isConfigValue`.
pub fn is_config_value(env: &Env, target: Node) -> bool {
    !target.is("Literal") && reads_config(env, target, MAX_STEPS + 1)
}
