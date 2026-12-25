//! no-wait-for-side-effects and no-wait-for-snapshot.
use super::super::Tools;
use super::super::nodes::{closest_call, identifier, is_named, name, property_identifier};
use crate::typescript::rules::support::view::Node;

const SIDE_EFFECTS: &str = "testing-library/no-wait-for-side-effects";
const SNAPSHOT: &str = "testing-library/no-wait-for-snapshot";
const SIDE_EFFECT_MESSAGE: &str = "Avoid using side effects within `waitFor` callback";

/// `isCallerWaitFor`: the function's parent is a call whose head is `waitFor`.
fn caller_wait_for<'v>(function: Node<'v>, tools: &Tools<'_, '_, 'v>) -> Option<Node<'v>> {
    let call = function.parent()?;
    property_identifier(Some(call))
        .filter(|head| tools.detect.is_async_util_named(*head, &["waitFor"]))
        .map(|_| call)
}

fn is_side_effect_util<'v>(node: Option<Node<'v>>, tools: &Tools<'_, '_, 'v>) -> bool {
    node.is_some_and(|node| {
        tools.detect.is_fire_event_util(node)
            || tools.detect.is_user_event_util(node)
            || tools.detect.is_render_util(node)
    })
}

fn renders<'v>(node: Option<Node<'v>>, tools: &Tools<'_, '_, 'v>) -> bool {
    property_identifier(node).is_some_and(|head| tools.detect.is_render_util(head))
}

fn is_render_assignment<'v>(node: Node<'v>, tools: &Tools<'_, '_, 'v>) -> bool {
    node.is("AssignmentExpression") && renders(node.node("right"), tools)
}

fn is_side_effect<'v>(statement: Node<'v>, tools: &Tools<'_, '_, 'v>) -> bool {
    let declaration = statement.is("VariableDeclaration");
    if !declaration && !statement.is("ExpressionStatement") {
        return false;
    }
    let declarations = statement.nodes("declarations");
    if declaration
        && declarations
            .iter()
            .any(|declarator| tools.detect.is_render_declarator(*declarator))
    {
        return true;
    }
    if statement
        .node("expression")
        .is_some_and(|expression| is_render_assignment(expression, tools))
    {
        return true;
    }
    let effect = |declarator: &Node<'v>| {
        declarator
            .node("init")
            .filter(|init| init.is("CallExpression"))
            .is_some_and(|init| is_side_effect_util(property_identifier(Some(init)), tools))
    };
    if declaration && declarations.iter().any(effect) {
        return true;
    }
    is_side_effect_util(property_identifier(Some(statement)), tools)
}

/// `CallExpression > ArrowFunctionExpression > BlockStatement` and `CallExpression > FunctionExpression > BlockStatement`.
pub fn block<'v>(block: Node<'v>, function: Node<'v>, tools: &mut Tools<'_, '_, 'v>) {
    let Some(call) = caller_wait_for(function, tools) else {
        return;
    };
    if call
        .node("callee")
        .is_some_and(|callee| callee.is("MemberExpression") && is_named(callee.node("property"), "then"))
    {
        return;
    }
    let effects: Vec<Node> = block
        .nodes("body")
        .into_iter()
        .filter(|statement| is_side_effect(*statement, tools))
        .collect();
    for effect in effects {
        tools.report(SIDE_EFFECTS, effect, SIDE_EFFECT_MESSAGE.to_string());
    }
}

/// `CallExpression > ArrowFunctionExpression > CallExpression`, `> AssignmentExpression` and `> SequenceExpression`.
pub fn implicit_return<'v>(node: Node<'v>, arrow: Node<'v>, tools: &mut Tools<'_, '_, 'v>) {
    if caller_wait_for(arrow, tools).is_none() {
        return;
    }
    let head = if node.is("CallExpression") {
        property_identifier(node.node("callee"))
    } else {
        None
    };
    let renders_in_assignment = is_render_assignment(node, tools)
        || node.is("SequenceExpression")
            && node
                .nodes("expressions")
                .into_iter()
                .any(|expression| is_render_assignment(expression, tools));
    if head.is_none() && !renders_in_assignment || head.is_some() && !is_side_effect_util(head, tools) {
        return;
    }
    tools.report(SIDE_EFFECTS, node, SIDE_EFFECT_MESSAGE.to_string());
}

/// `Identifier[name=/^(toMatchSnapshot|toMatchInlineSnapshot)$/]`, reported with the closest async util around it.
pub fn snapshot<'v>(node: Node<'v>, tools: &mut Tools<'_, '_, 'v>) {
    let label = name(node);
    if label != "toMatchSnapshot" && label != "toMatchInlineSnapshot" {
        return;
    }
    let mut at = closest_call(node, false);
    while let Some(call) = at {
        let callee = call.node("callee");
        let util = identifier(callee).or_else(|| {
            callee
                .filter(|callee| callee.is("MemberExpression"))
                .and_then(|callee| identifier(callee.node("property")))
        });
        if let Some(util) = util.filter(|util| tools.detect.is_async_util(*util)) {
            tools.report(
                SNAPSHOT,
                node,
                format!("A snapshot can't be generated inside of a `{}` call", name(util)),
            );
            return;
        }
        at = call.parent().and_then(|parent| closest_call(parent, false));
    }
}
