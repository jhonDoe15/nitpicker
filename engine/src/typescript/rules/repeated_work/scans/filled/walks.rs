//! `filled/walks.mts`: the loop around a `push` that walks a whole list from its start.
use super::super::positional::counted_loop;
use crate::typescript::rules::repeated_runs::{called_member, is_function, member_name, some_node};
use crate::typescript::rules::repeated_work::plain;
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::rules::value_collections::costly_forms::lookup::read_only::is_assignment_target;

const PLAIN_STEPS: &[&str] = &["BlockStatement", "ExpressionStatement", "IfStatement"];

#[derive(Clone, Copy)]
pub struct Walk<'s> {
    /// The loop, or the statement that calls `forEach`.
    pub node: Node<'s>,
    /// What a `continue` or a `return` goes on from: the loop, or the callback.
    pub pass: Node<'s>,
    pub body: Node<'s>,
    pub list: Node<'s>,
}

fn list_of(node: Node) -> Option<Node> {
    let value = plain(node);
    let member = value.is("CallExpression").then(|| called_member(value)).flatten();
    match member.filter(|member| member_name(*member).as_deref() == Some("entries")) {
        Some(member) => member.node("object"),
        None => Some(value),
    }
}

fn starts_at_zero(walk: Node) -> bool {
    let first = walk
        .node("init")
        .and_then(|init| init.nodes("declarations").into_iter().next());
    let from = first
        .and_then(|declarator| declarator.node("init"))
        .filter(|from| from.is("Literal"));
    from.is_some_and(|from| matches!(from.get("value"), Value::Number(number) if number == 0.0))
}

fn is_index(node: Option<Node>, index: &str) -> bool {
    node.is_some_and(|node| node.is("Identifier") && node.name().as_deref() == Some(index))
}

fn steps_by_one(walk: Node, index: &str) -> bool {
    let Some(update) = walk.node("update") else {
        return false;
    };
    let operator = update.text("operator");
    match (update.kind(), operator.as_deref()) {
        ("UpdateExpression", Some("++")) => is_index(update.node("argument"), index),
        ("AssignmentExpression", Some("+=")) => {
            let one = update.node("right").is_some_and(|right| {
                right.is("Literal") && matches!(right.get("value"), Value::Number(number) if number == 1.0)
            });
            one && is_index(update.node("left"), index)
        }
        _ => false,
    }
}

fn walks_every_item(walk: Node, index: &str) -> bool {
    let sets_index = |body: Node| {
        some_node(body, &mut |node| {
            is_index(Some(node), index) && is_assignment_target(node)
        })
    };
    starts_at_zero(walk) && steps_by_one(walk, index) && !walk.node("body").is_some_and(sets_index)
}

fn called_walk(callback: Node) -> Option<Walk> {
    let call = callback.parent().filter(|call| call.is("CallExpression"))?;
    let member = called_member(call).filter(|member| member_name(*member).as_deref() == Some("forEach"))?;
    let node = call.parent().filter(|statement| statement.is("ExpressionStatement"))?;
    Some(Walk {
        node,
        pass: callback,
        body: callback.node("body")?,
        list: member.node("object")?,
    })
}

/// `walkAround`.
pub fn walk_around(push: Node) -> Option<Walk> {
    let holder = push.ancestors().find(|outer| !PLAIN_STEPS.contains(&outer.kind()))?;
    let list = match holder.kind() {
        "ForOfStatement" => list_of(holder.node("right")?)?,
        "ForStatement" => {
            counted_loop(holder)
                .filter(|(index, _)| walks_every_item(holder, index))?
                .1
        }
        _ if is_function(holder) => return called_walk(holder),
        _ => return None,
    };
    Some(Walk {
        node: holder,
        pass: holder,
        body: holder.node("body")?,
        list,
    })
}
