//! `steady-names.mts`: the names a loop writes that still hold the same kind of value on every pass: a constant, the
//! time, or the awaited result of a call whose own input stays the same (the task a worker claimed).
use super::pass_changes::{pass_nodes, target_names, written_target};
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

const CONVERSIONS: [&str; 5] = ["String", "Number", "BigInt", "parseInt", "parseFloat"];

struct Write<'v> {
    target: Node<'v>,
    value: Option<Node<'v>>,
}

/// The names whose value changes, and which names the loop writes as a property.
pub struct Changing {
    names: HashSet<String>,
    properties: HashSet<String>,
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
    let Some(awaited) = plain.node("argument").filter(|_| plain.is("AwaitExpression")) else {
        return Vec::new();
    };
    let awaited = unwrap(awaited, TYPE_WRAPPERS);
    match awaited.kind() {
        "TaggedTemplateExpression" => vec![awaited],
        "CallExpression" => {
            let inner = inner_calls(awaited)
                .into_iter()
                .filter(|call| !is_consuming_call(*call));
            [awaited].into_iter().chain(inner).collect()
        }
        _ => Vec::new(),
    }
}

fn is_conversion(node: Node) -> bool {
    let Some(callee) = node.node("callee").filter(|_| node.is("CallExpression")) else {
        return false;
    };
    if callee.is("Identifier") {
        return callee.name().is_some_and(|name| CONVERSIONS.contains(&name.as_ref()));
    }
    let field = callee
        .node("object")
        .is_some_and(|object| object.is("MemberExpression"));
    field && callee_name(Some(callee)) == "toString" && node.nodes("arguments").is_empty()
}

fn is_work(node: Node) -> bool {
    if is_conversion(node) {
        return false;
    }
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

/// `readsChanging`: the node reads a changing variable, or a changing property that the loop writes as a property.
pub fn reads_changing(node: Node, changing: &Changing) -> bool {
    let name = callee_name(Some(node));
    if !changing.names.contains(&name) {
        return false;
    }
    let called = node
        .parent()
        .is_some_and(|parent| parent.is("CallExpression") && parent.node("callee") == Some(node));
    if node.is("Identifier") {
        is_reference(node)
    } else {
        !called && changing.properties.contains(&name)
    }
}

fn is_steady(write: &Write, changing: &Changing) -> bool {
    let Some(value) = write.value else { return false };
    let awaited = awaited_calls(value);
    descendants(value, never)
        .into_iter()
        .all(|node| !reads_changing(node, changing) && (!is_work(node) || awaited.contains(&node) || is_clock(node)))
}

fn write_of(node: Node) -> Option<Write> {
    if node.is("VariableDeclarator") {
        let value = node.node("init")?;
        return Some(Write {
            target: node.node("id")?,
            value: Some(value),
        });
    }
    let assigns = node.is("AssignmentExpression") && node.text("operator").as_deref() == Some("=");
    Some(Write {
        target: written_target(node)?,
        value: node.node("right").filter(|_| assigns),
    })
}

fn names_of<'w, 'v: 'w>(writes: impl Iterator<Item = &'w Write<'v>>) -> impl Iterator<Item = String> {
    writes.flat_map(|write| target_names(Some(write.target)))
}

/// `unsteadyNames`; `None` when the compiler refused.
pub fn unsteady_names(types: &RefCell<Types>, lp: Node) -> Option<Changing> {
    let mut always = item_names(&Site::Loop(lp));
    always.extend(outer_names(types, lp)?);
    let writes: Vec<Write> = pass_nodes(lp).into_iter().filter_map(write_of).collect();
    let mut changing = Changing {
        names: always.iter().cloned().chain(names_of(writes.iter())).collect(),
        properties: names_of(writes.iter().filter(|write| write.target.is("MemberExpression"))).collect(),
    };
    loop {
        let unsteady = writes.iter().filter(|write| !is_steady(write, &changing));
        let names = always.iter().cloned().chain(names_of(unsteady)).collect();
        if names == changing.names {
            return Some(changing);
        }
        changing.names = names;
    }
}
