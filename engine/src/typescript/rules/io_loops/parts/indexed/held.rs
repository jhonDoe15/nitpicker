//! `held-parts.mts`: a part picked by the index of a loop over the parts, or taken off a list that the loop empties.
use crate::typescript::rules::collections::loops::Site;
use crate::typescript::rules::io_loops::parts::lists::holds_parts;
use crate::typescript::rules::io_loops::parts::values::Values;
use crate::typescript::rules::loop_repeats::names::{callee_name, descendants, is_function, name_of};
use crate::typescript::rules::support::view::{Node, Value};

const TAKERS: [&str; 2] = ["shift", "pop"];

fn reads_length(value: Node, list: Node) -> bool {
    let name = callee_name(Some(list));
    descendants(value, is_function).into_iter().any(|node| {
        node.is("MemberExpression")
            && callee_name(Some(node)) == "length"
            && !name.is_empty()
            && callee_name(node.node("object")) == name
    })
}

fn identifier_name(node: Option<Node>) -> Option<String> {
    name_of(node.filter(|node| node.is("Identifier")))
}

fn has_operator(node: Node, operator: &str) -> bool {
    node.text("operator").as_deref() == Some(operator)
}

fn is_number(node: Option<Node>, expected: f64) -> bool {
    node.is_some_and(|node| node.is("Literal") && node.get("value") == Value::Number(expected))
}

fn counts_over(index: &str, lp: Node, list: Node) -> bool {
    let named = |node: Option<Node>| identifier_name(node).as_deref() == Some(index);
    let init = lp.node("init").filter(|init| init.is("VariableDeclaration"));
    let declared = init.is_some_and(|init| {
        init.nodes("declarations")
            .iter()
            .any(|each| named(each.node("id")) && is_number(each.node("init"), 0.0))
    });
    let raised = lp.node("update").is_some_and(|update| {
        (update.is("UpdateExpression") && has_operator(update, "++") && named(update.node("argument")))
            || (update.is("AssignmentExpression")
                && has_operator(update, "+=")
                && is_number(update.node("right"), 1.0)
                && named(update.node("left")))
    });
    let tested = lp.node("test").is_some_and(|test| {
        test.is("BinaryExpression")
            && has_operator(test, "<")
            && named(test.node("left"))
            && test.node("right").is_some_and(|right| reads_length(right, list))
    });
    declared && raised && tested
}

fn picked_list<'v>(node: Node<'v>, lp: Node<'v>) -> Option<Node<'v>> {
    if node.is("MemberExpression") {
        let index = identifier_name(node.node("property").filter(|_| node.flag("computed")))?;
        return node
            .node("object")
            .filter(|list| lp.is("ForStatement") && counts_over(&index, lp, *list));
    }
    let callee = node
        .node("callee")
        .filter(|callee| node.is("CallExpression") && callee.is("MemberExpression"))?;
    if !TAKERS.contains(&callee_name(Some(callee)).as_str()) {
        return None;
    }
    let test = lp.node("test")?;
    callee.node("object").filter(|list| reads_length(test, *list))
}

/// `isHeldPart`; `None` when the compiler refused.
pub fn is_held_part<'v>(values: Values<'_, '_, 'v>, node: Node<'v>, found: &Site<'v>) -> Option<bool> {
    let Site::Loop(lp) = found else { return Some(false) };
    let Some(list) = picked_list(node, *lp) else {
        return Some(false);
    };
    Some(holds_parts(values.scopes, list) && !values.is_text(node))
}
