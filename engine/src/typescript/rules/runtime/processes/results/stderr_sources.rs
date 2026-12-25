//! `stderr-sources.mts`: whether a text is the standard error of a finished child process.
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::runtime::processes::callees::callee_method;
use crate::typescript::rules::runtime::processes::messages::text_base::{plain_value, text_base};
use crate::typescript::rules::runtime::walk::name_of;
use crate::typescript::rules::support::scope::{Def, DefKind};
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::test_assertions::unowned_async::nodes::ModuleBindings;

const RESULT_CALLS: [&str; 6] = [
    "spawnSync",
    "execa",
    "execaSync",
    "execaCommand",
    "execaCommandSync",
    "execaNode",
];
const PROMISE_CALLS: [&str; 2] = ["exec", "execFile"];

/// `Sources`: where results of child processes come from.
#[derive(Clone, Copy)]
pub struct Sources<'s, 'a, 'v, 'b> {
    pub env: Env<'s, 'a, 'v>,
    pub bindings: &'b ModuleBindings,
}

fn is_result_call(sources: Sources, node: Option<Node>) -> bool {
    let Some(node) = node else { return false };
    let awaited = node.is("AwaitExpression");
    let Some(call) = (if awaited { node.node("argument") } else { Some(node) })
        .map(plain_value)
        .filter(|call| call.is("CallExpression"))
    else {
        return false;
    };
    let method = call
        .node("callee")
        .and_then(|callee| callee_method(callee, sources.bindings))
        .unwrap_or_default();
    RESULT_CALLS.contains(&method.as_str()) || (awaited && PROMISE_CALLS.contains(&method.as_str()))
}

fn definition_of<'v>(sources: Sources<'_, '_, 'v, '_>, id: Node<'v>) -> Option<Def<'v>> {
    sources.env.single_def(id)
}

fn is_const(definition: &Def) -> bool {
    definition
        .node
        .parent()
        .and_then(|declaration| declaration.text("kind"))
        .as_deref()
        == Some("const")
}

fn held_result<'v>(sources: Sources<'_, '_, 'v, '_>, node: Node<'v>) -> bool {
    if !node.is("Identifier") {
        return is_result_call(sources, Some(node));
    }
    let Some(definition) = definition_of(sources, node) else {
        return false;
    };
    definition.kind == DefKind::Variable
        && is_const(&definition)
        && definition.node.node("id").is_some_and(|id| id.is("Identifier"))
        && is_result_call(sources, definition.node.node("init"))
}

fn callback_stderr(sources: Sources, definition: &Def) -> bool {
    if definition.kind != DefKind::Parameter {
        return false;
    }
    let function = definition.node;
    let Some(call) = function.parent().filter(|call| call.is("CallExpression")) else {
        return false;
    };
    let is_third = function.list("params").get(2).copied().flatten() == Some(definition.name);
    let last = call.nodes("arguments").last().copied() == Some(function);
    let method = call
        .node("callee")
        .and_then(|callee| callee_method(callee, sources.bindings))
        .unwrap_or_default();
    is_third && last && PROMISE_CALLS.contains(&method.as_str())
}

fn destructured_stderr(sources: Sources, definition: &Def) -> bool {
    if definition.kind != DefKind::Variable || !definition.node.node("id").is_some_and(|id| id.is("ObjectPattern")) {
        return false;
    }
    let Some(property) = definition.name.parent().filter(|property| property.is("Property")) else {
        return false;
    };
    property.node("value") == Some(definition.name)
        && name_of(property.node("key")).as_deref() == Some("stderr")
        && is_result_call(sources, definition.node.node("init"))
}

/// `isStderrText`.
pub fn is_stderr_text<'v>(sources: Sources<'_, '_, 'v, '_>, node: Node<'v>) -> bool {
    let base = text_base(node);
    if base.is("MemberExpression") {
        let stderr = !base.flag("computed") && name_of(base.node("property")).as_deref() == Some("stderr");
        return stderr
            && base
                .node("object")
                .is_some_and(|object| held_result(sources, plain_value(object)));
    }
    if !base.is("Identifier") {
        return false;
    }
    definition_of(sources, base)
        .is_some_and(|definition| callback_stderr(sources, &definition) || destructured_stderr(sources, &definition))
}
