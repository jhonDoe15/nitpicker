//! `guards.mts`: a `push` that only runs when the array does not hold the item yet, so `add` keeps the same items.
use super::membership::membership_of;
use crate::typescript::rules::Context;
use crate::typescript::rules::patterns::syntax::operands_of;
use crate::typescript::rules::repeated_runs::{member_chain, some_node, unwrapped};
use crate::typescript::rules::support::fixes::edits::text_of;
use crate::typescript::rules::support::view::Node;

const EXITS: &[&str] = &[
    "ReturnStatement",
    "ContinueStatement",
    "BreakStatement",
    "ThrowStatement",
];

struct Guard<'g, 'v> {
    references: &'g [Node<'v>],
    text: &'g str,
}

fn receiver_of(node: Node) -> Option<Node> {
    let call = if node.is("BinaryExpression") {
        unwrapped(node.node("left")?)
    } else {
        node
    };
    let callee = call
        .node("callee")
        .filter(|_| call.is("CallExpression"))
        .map(unwrapped)?;
    callee
        .node("object")
        .filter(|object| callee.is("MemberExpression") && object.is("Identifier"))
}

/// `meaningOf`: the element a membership test of the array tests, and whether it asks for presence once negated.
fn meaning_of<'v>(node: Node<'v>, references: &[Node<'v>]) -> Option<(Node<'v>, bool)> {
    let mut current = unwrapped(node);
    let mut negations = 0;
    while current.is("UnaryExpression") && current.text("operator").as_deref() == Some("!") {
        current = unwrapped(current.node("argument")?);
        negations += 1;
    }
    let receiver = receiver_of(current).filter(|receiver| references.contains(receiver))?;
    let membership = membership_of(receiver).filter(|membership| membership.replaced == current)?;
    Some((membership.element, membership.present == (negations % 2 == 0)))
}

fn is_exit(statement: Option<Node>) -> bool {
    let Some(statement) = statement else { return false };
    if statement.is("BlockStatement") {
        let body = statement.nodes("body");
        return body.len() == 1 && EXITS.contains(&body[0].kind());
    }
    EXITS.contains(&statement.kind())
}

fn pushed_statement(push: Node) -> Option<Node> {
    let holder = push.parent()?;
    if holder.is("ExpressionStatement") {
        return Some(holder);
    }
    let statement = holder.parent()?;
    let guarded = holder.is("LogicalExpression")
        && holder.text("operator").as_deref() == Some("&&")
        && holder.node("right") == Some(push);
    (guarded && statement.is("ExpressionStatement")).then_some(statement)
}

fn changes_values(test: Node) -> bool {
    some_node(test, &mut |node| {
        node.is("AssignmentExpression") || node.is("UpdateExpression")
    })
}

fn mentions(context: &Context, guard: &Guard, test: Option<Node>, (operator, present): (&str, bool)) -> bool {
    let Some(test) = test.filter(|test| !changes_values(*test)) else {
        return false;
    };
    operands_of(test, operator).into_iter().any(|operand| {
        meaning_of(operand, guard.references)
            .is_some_and(|(element, meant)| meant == present && text_of(context, element) == guard.text)
    })
}

fn guarding_if(statement: Node) -> Option<Node> {
    let holder = statement.parent()?;
    if holder.is("IfStatement") {
        return (holder.node("consequent") == Some(statement)).then_some(holder);
    }
    let owner = holder.parent()?;
    let first = holder.nodes("body").first() == Some(&statement);
    (holder.is("BlockStatement") && first && owner.is("IfStatement") && owner.node("consequent") == Some(holder))
        .then_some(owner)
}

fn block_guard(context: &Context, guard: &Guard, statement: Node) -> bool {
    if let Some(owner) = guarding_if(statement) {
        return mentions(context, guard, owner.node("test"), ("&&", false));
    }
    let Some(holder) = statement
        .parent()
        .filter(|holder| holder.is("BlockStatement") || holder.is("Program"))
    else {
        return false;
    };
    let body = holder.nodes("body");
    let before = body
        .iter()
        .position(|item| *item == statement)
        .and_then(|index| index.checked_sub(1))
        .map(|index| body[index]);
    before.is_some_and(|before| {
        before.is("IfStatement")
            && before.node("alternate").is_none()
            && is_exit(before.node("consequent"))
            && mentions(context, guard, before.node("test"), ("||", true))
    })
}

fn is_plain_member(node: &Node) -> bool {
    !node.is("MemberExpression")
        || !(node.flag("optional")
            || (node.flag("computed") && !node.node("property").is_some_and(|property| property.is("Literal"))))
}

/// `isSimpleValue`: a name, `this` or a literal, perhaps under plain member reads.
fn is_simple_value(node: Node) -> bool {
    let chain = member_chain(node);
    let base = chain
        .last()
        .is_some_and(|base| base.is("Identifier") || base.is("ThisExpression") || base.is("Literal"));
    chain.iter().all(is_plain_member) && base
}

/// `isGuardedPush`.
pub fn is_guarded_push(context: &Context, push: Node, references: &[Node]) -> bool {
    let Some(element) = push.list("arguments").first().copied().flatten() else {
        return false;
    };
    let Some(statement) = pushed_statement(push) else {
        return false;
    };
    if !is_simple_value(element) {
        return false;
    }
    let guard = Guard {
        references,
        text: text_of(context, element),
    };
    match push.parent().filter(|parent| parent.is("LogicalExpression")) {
        Some(parent) => mentions(context, &guard, parent.node("left"), ("&&", false)),
        None => block_guard(context, &guard, statement),
    }
}
