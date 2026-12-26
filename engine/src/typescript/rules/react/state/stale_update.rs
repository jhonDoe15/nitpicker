//! `react-no-stale-state-update`: a `useState` setter called with a value built from the state variable, after an
//! `await` in an async function or after the same setter was called earlier in the block.
use super::{setter_pair, state_references};
use crate::typescript::rules::Context;
use crate::typescript::rules::react::effects::argument;
use crate::typescript::rules::react::{enclosing_function, is_effect_callback, own_nodes};
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::nodes::unwrap;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::{Node, View};
use oxc_semantic::SymbolId;

const RULE: &str = "react-no-stale-state-update";
const AFTER_AWAIT: &str = "`{state}` still holds the value from the render that created this function, but the function has waited on an `await` since: an update made in the meantime is overwritten. Pass an updater, which receives the current value: `{setter}((current) => ...)`.";
const REPEATED: &str = "`{setter}` was already called earlier in this block, and `{state}` does not change until the next render, so this call overwrites that update. Make one call, or pass an updater that receives the pending value: `{setter}((current) => ...)`.";
const ASSERTIONS: [&str; 3] = ["TSAsExpression", "TSSatisfiesExpression", "TSTypeAssertion"];
const ARITHMETIC: [&str; 6] = ["+", "-", "*", "/", "%", "**"];
const SHORT_CIRCUITS: [&str; 3] = ["||=", "&&=", "??="];
const BRANCHES: [&str; 12] = [
    "IfStatement",
    "ConditionalExpression",
    "LogicalExpression",
    "SwitchStatement",
    "CatchClause",
    "ForStatement",
    "ForInStatement",
    "ForOfStatement",
    "WhileStatement",
    "DoWhileStatement",
    "LabeledStatement",
    "ChainExpression",
];

fn builds_next_value(argument: Node) -> bool {
    let value = unwrap(argument, &ASSERTIONS);
    match value.kind() {
        "ArrayExpression" | "ObjectExpression" => true,
        "BinaryExpression" => value
            .text("operator")
            .is_some_and(|operator| ARITHMETIC.contains(&operator.as_ref())),
        _ => false,
    }
}

fn may_be_skipped(ancestor: Node, below: Node) -> bool {
    match ancestor.kind() {
        "AssignmentExpression" => ancestor
            .text("operator")
            .is_some_and(|operator| SHORT_CIRCUITS.contains(&operator.as_ref())),
        "BlockStatement" => {
            let is_try_block = ancestor
                .parent()
                .is_some_and(|parent| parent.is("TryStatement") && parent.node("block") == Some(ancestor));
            is_try_block && ancestor.list("body").first().copied().flatten() != Some(below)
        }
        kind => BRANCHES.contains(&kind),
    }
}

fn is_certain(node: Node, statement: Node) -> bool {
    let mut below = node;
    for ancestor in node.ancestors() {
        if may_be_skipped(ancestor, below) {
            return false;
        }
        if ancestor == statement {
            break;
        }
        below = ancestor;
    }
    true
}

fn always_awaits(statement: Node) -> bool {
    own_nodes(statement)
        .into_iter()
        .any(|node| node.is("AwaitExpression") && is_certain(node, statement))
}

fn earlier_siblings(node: Node) -> Vec<Node> {
    let Some(block) = node.parent().filter(|parent| parent.is("BlockStatement")) else {
        return Vec::new();
    };
    let body = block.list("body");
    let at = body
        .iter()
        .position(|statement| *statement == Some(node))
        .unwrap_or(body.len() - 1);
    body[..at].iter().copied().flatten().collect()
}

fn awaited_before(statement: Node, function: Node) -> bool {
    let within = std::iter::once(statement)
        .chain(statement.ancestors())
        .take_while(|node| *node != function);
    within
        .into_iter()
        .any(|node| earlier_siblings(node).into_iter().any(always_awaits))
}

fn called_earlier(scopes: &Scopes, statement: Node, setter: Node) -> bool {
    let variable = variable_of(scopes, setter);
    earlier_siblings(statement).into_iter().any(|earlier| {
        let call = earlier
            .node("expression")
            .filter(|call| earlier.is("ExpressionStatement") && call.is("CallExpression"));
        let callee = call
            .and_then(|call| call.node("callee"))
            .filter(|callee| callee.is("Identifier"));
        callee.is_some_and(|callee| variable_of(scopes, callee) == variable)
    })
}

fn reruns_with_state(view: &View, scopes: &Scopes, statement: Node, state: SymbolId) -> bool {
    statement.ancestors().any(|ancestor| {
        let dependencies = if is_effect_callback(scopes, ancestor) {
            ancestor.parent().and_then(|call| argument(call, 1))
        } else {
            None
        };
        dependencies.is_some_and(|dependencies| {
            state_references(view, scopes, state)
                .iter()
                .any(|reference| dependencies.contains(reference.identifier))
        })
    })
}

fn stale_form(scopes: &Scopes, statement: Node, setter: Node) -> Option<&'static str> {
    let function = enclosing_function(statement)?;
    if function.flag("async") && awaited_before(statement, function) {
        return Some(AFTER_AWAIT);
    }
    called_earlier(scopes, statement, setter).then_some(REPEATED)
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let mut found = Vec::new();
    for node in view.nodes().filter(|node| node.is("CallExpression")) {
        let Some(statement) = node.parent().filter(|parent| parent.is("ExpressionStatement")) else {
            continue;
        };
        let Some(callee) = node.node("callee").filter(|callee| callee.is("Identifier")) else {
            continue;
        };
        let Some(argument) = argument(node, 0).filter(|argument| builds_next_value(*argument)) else {
            continue;
        };
        let Some(state) = setter_pair(scopes, callee)
            .filter(|pair| pair.hook == "useState")
            .and_then(|pair| pair.state)
        else {
            continue;
        };
        if !state_references(view, scopes, state)
            .iter()
            .any(|reference| argument.contains(reference.identifier))
        {
            continue;
        }
        let Some(template) = stale_form(scopes, statement, callee) else {
            continue;
        };
        if !reruns_with_state(view, scopes, statement, state) {
            let text = template
                .replace("{state}", scopes.name(state))
                .replace("{setter}", &callee.name().unwrap_or_default());
            found.push((node, text));
        }
    }
    for (node, text) in found {
        context.report_range(RULE, node.start(), Some(node.end()), text);
    }
}
