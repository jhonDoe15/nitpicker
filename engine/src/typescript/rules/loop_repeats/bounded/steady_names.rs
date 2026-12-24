//! `steady-names.mts`: the names a loop writes that still hold the same kind of value on every pass: a constant, the
//! time, or the awaited result of a call whose own input stays the same (the task a worker claimed).
use super::pass_changes::{pass_nodes, target_names, written_names};
use crate::typescript::rules::collections::loops::Site;
use crate::typescript::rules::loop_repeats::chains::inner_calls;
use crate::typescript::rules::loop_repeats::names::{callee_name, descendants, is_consuming_call, item_names, never};
use crate::typescript::rules::loop_repeats::paging::is_reference;
use crate::typescript::rules::loop_repeats::polling::outer_names;
use crate::typescript::rules::support::nodes::{TYPE_WRAPPERS, unwrap};
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use std::cell::RefCell;
use std::collections::HashSet;

struct Write<'v> {
    names: Vec<String>,
    value: Option<Node<'v>>,
}

fn is_clock(node: Node) -> bool {
    let callee = node.node("callee");
    if node.is("NewExpression") {
        return callee_name(callee) == "Date";
    }
    let member = callee.filter(|callee| node.is("CallExpression") && callee.is("MemberExpression"));
    member.is_some_and(|member| {
        matches!(callee_name(member.node("object")).as_str(), "Date" | "performance")
            && callee_name(Some(member)) == "now"
    })
}

fn awaited_calls(value: Node) -> Vec<Node> {
    let plain = unwrap(value, TYPE_WRAPPERS);
    let Some(awaited) = plain.node("argument").filter(|_| plain.is("AwaitExpression")) else { return Vec::new() };
    let awaited = unwrap(awaited, TYPE_WRAPPERS);
    match awaited.kind() {
        "TaggedTemplateExpression" => vec![awaited],
        "CallExpression" => {
            let inner = inner_calls(awaited).into_iter().filter(|call| !is_consuming_call(*call));
            [awaited].into_iter().chain(inner).collect()
        }
        _ => Vec::new(),
    }
}

fn is_work(node: Node) -> bool {
    matches!(
        node.kind(),
        "CallExpression"
            | "NewExpression"
            | "TaggedTemplateExpression"
            | "UpdateExpression"
            | "AssignmentExpression"
            | "YieldExpression"
    )
}

/// `readName`: the variable or the property a node reads, empty for a key, a called method and everything else.
pub fn read_name(node: Node) -> String {
    let called = node.parent().is_some_and(|parent| parent.is("CallExpression") && parent.node("callee") == Some(node));
    let read = if node.is("Identifier") { is_reference(node) } else { !called };
    if read { callee_name(Some(node)) } else { String::new() }
}

fn is_steady(write: &Write, changing: &HashSet<String>) -> bool {
    let Some(value) = write.value else { return false };
    let awaited = awaited_calls(value);
    descendants(value, never).into_iter().all(|node| {
        !changing.contains(&read_name(node)) && (!is_work(node) || awaited.contains(&node) || is_clock(node))
    })
}

fn write_of(node: Node) -> Write {
    if node.is("VariableDeclarator") {
        let value = node.node("init");
        return Write { names: value.map(|_| target_names(node.node("id"))).unwrap_or_default(), value };
    }
    let assigns = node.is("AssignmentExpression") && node.text("operator").as_deref() == Some("=");
    Write { names: written_names(node), value: node.node("right").filter(|_| assigns) }
}

/// `unsteadyNames`; `None` when the compiler refused.
pub fn unsteady_names(types: &RefCell<Types>, lp: Node) -> Option<HashSet<String>> {
    let mut always = item_names(&Site::Loop(lp));
    always.extend(outer_names(types, lp)?);
    let writes: Vec<Write> = pass_nodes(lp).into_iter().map(write_of).filter(|write| !write.names.is_empty()).collect();
    let mut changing = always.clone();
    changing.extend(writes.iter().flat_map(|write| write.names.iter().cloned()));
    loop {
        let mut next = always.clone();
        let unsteady = writes.iter().filter(|write| !is_steady(write, &changing));
        next.extend(unsteady.flat_map(|write| write.names.iter().cloned()));
        if next == changing {
            return Some(changing);
        }
        changing = next;
    }
}
