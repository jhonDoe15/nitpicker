//! `aligned-lists.mts`: a list mapped from the one it is paired with, and two sequences compared item by item.
use crate::typescript::rules::repeated_runs::{called_member, is_function, member_name};
use crate::typescript::rules::repeated_work::{first_def, is_const_declarator, plain, text_of};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;

const MAX_LINKS: usize = 3;
/// Methods whose result has an entry for every entry of the list they are called on, in the same order.
const KEEPING_STEPS: [&str; 4] = ["map", "join", "split", "trim"];
/// Built-in functions that keep the entries of the list they are given.
const KEEPING_CALLS: [(&str, &str); 3] = [("Promise", "all"), ("Promise", "allSettled"), ("Array", "from")];

fn maps_over(node: Node, name: &str) -> bool {
    let Some(callee) = node
        .node("callee")
        .filter(|callee| node.is("CallExpression") && callee.is("MemberExpression"))
    else {
        return false;
    };
    let object = callee.node("object").filter(|object| object.is("Identifier"));
    object.is_some_and(|object| object.name().as_deref() == Some(name)) && member_name(callee).as_deref() == Some("map")
}

/// The list a call takes its entries from.
fn called_on<'s>(call: Node<'s>) -> Option<Node<'s>> {
    let callee = call.node("callee")?;
    let given = call.nodes("arguments");
    let only = given
        .first()
        .copied()
        .filter(|argument| given.len() == 1 && !argument.is("SpreadElement"));
    if !callee.is("MemberExpression") {
        return only;
    }
    let method = member_name(callee)?;
    let object = callee.node("object")?;
    if object
        .name()
        .is_some_and(|owner| KEEPING_CALLS.contains(&(owner.as_ref(), method.as_str())))
    {
        return only;
    }
    KEEPING_STEPS.contains(&method.as_str()).then_some(object)
}

fn const_initializer<'s>(scopes: &Scopes<'_, 's>, name: Node<'s>) -> Option<Node<'s>> {
    first_def(scopes, name)
        .map(|definition| definition.node)
        .filter(|declarator| is_const_declarator(*declarator))?
        .node("init")
}

/// Whether the value of a list is followed back, step by step, to `source.map(...)`. A step that can change the number
/// or order of the entries ends the trail.
pub fn is_mapped_from<'s>(scopes: &Scopes<'_, 's>, list: Node<'s>, source: Node<'s>) -> bool {
    let (mut value, origin) = (plain(list), plain(source));
    let Some(name) = origin
        .name()
        .filter(|_| value.is("Identifier") && origin.is("Identifier"))
    else {
        return false;
    };
    let mut links = 0;
    loop {
        if maps_over(value, &name) {
            return true;
        }
        let next = match value.kind() {
            "Identifier" if links < MAX_LINKS => {
                links += 1;
                const_initializer(scopes, value)
            }
            "AwaitExpression" => value.node("argument"),
            "CallExpression" => called_on(value),
            _ => None,
        };
        let Some(next) = next else { return false };
        value = plain(next);
    }
}

fn is_element_equality(text: &str, callback: Node, other: &str) -> bool {
    let body = callback
        .node("body")
        .filter(|body| is_function(callback) && body.is("BinaryExpression"));
    let Some(body) = body.filter(|body| body.text("operator").as_deref() == Some("===")) else {
        return false;
    };
    let (Some(left), Some(right)) = (body.node("left"), body.node("right")) else {
        return false;
    };
    let params = callback.nodes("params");
    let Some(element) = params.first().map(|param| text_of(text, *param)) else {
        return false;
    };
    let index = params.get(1).map_or("", |param| text_of(text, *param));
    let sides = [text_of(text, left), text_of(text, right)];
    let read = format!("{other}[{index}]");
    sides.contains(&element) && sides.contains(&read.as_str())
}

pub fn is_sequence_equality(text: &str, call: Node, other: Node) -> bool {
    let Some(member) = called_member(call).filter(|member| member_name(*member).as_deref() == Some("every")) else {
        return false;
    };
    let Some(callback) = call.nodes("arguments").first().copied() else {
        return false;
    };
    let guard = call.parent().filter(|guard| {
        guard.is("LogicalExpression")
            && guard.text("operator").as_deref() == Some("&&")
            && guard.node("right") == Some(call)
    });
    let Some(test) = guard
        .and_then(|guard| guard.node("left"))
        .filter(|test| test.is("BinaryExpression") && test.text("operator").as_deref() == Some("==="))
    else {
        return false;
    };
    let (Some(object), Some(left), Some(right)) = (member.node("object"), test.node("left"), test.node("right")) else {
        return false;
    };
    let other = text_of(text, other);
    let lengths = [format!("{}.length", text_of(text, object)), format!("{other}.length")];
    let sides = [text_of(text, left), text_of(text, right)];
    sides.iter().all(|side| lengths.iter().any(|length| length == side))
        && sides[0] != sides[1]
        && is_element_equality(text, callback, other)
}
