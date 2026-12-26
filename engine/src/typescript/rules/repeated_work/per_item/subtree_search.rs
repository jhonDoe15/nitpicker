//! `no-subtree-search-per-ancestor`: a search of every child or the whole subtree at each step of a walk up a parent
//! chain. Ported from `no-subtree-search-per-ancestor.mts`.
use super::searches::{climbing_name, search_shown, subtree_searches};
use crate::typescript::rules::Context;
use crate::typescript::rules::repeated_runs::{Role, callback_role, is_function, some_node};
use crate::typescript::rules::repeated_work::{reads_memo, reads_name, text_of};
use crate::typescript::rules::support::view::Node;
use crate::typescript::strings::Halves;

const RULE: &str = "no-subtree-search-per-ancestor";
const LOOPS: &[&str] = &["ForStatement", "WhileStatement", "DoWhileStatement"];
const MAX_SHOWN: usize = 60;
const KEPT_SHOWN: usize = 57;

fn reads_name_outside(node: Node, name: &str, except: Node) -> bool {
    some_node(node, &mut |child| {
        child.is("Identifier") && child.name().as_deref() == Some(name) && !except.contains(child)
    })
}

fn test_of(node: Node) -> Option<Node> {
    match node.kind() {
        "IfStatement" | "ConditionalExpression" => node.node("test"),
        "SwitchStatement" => node.node("discriminant"),
        "LogicalExpression" => node.node("left"),
        _ => None,
    }
}

fn header_narrows(lp: Node, name: &str) -> bool {
    lp.node("test").is_some_and(|test| {
        some_node(test, &mut |node| {
            node.is("MemberExpression")
                && node
                    .node("object")
                    .is_some_and(|object| object.is("Identifier") && object.name().as_deref() == Some(name))
        })
    })
}

fn is_narrowed(lp: Node, body: Node, search: Node, name: &str) -> bool {
    header_narrows(lp, name)
        || some_node(body, &mut |node| {
            test_of(node).is_some_and(|test| {
                test.start() < search.start() && !test.contains(search) && reads_name_outside(test, name, search)
            })
        })
}

fn in_nested_function(search: Node, lp: Node) -> bool {
    search
        .ancestors()
        .take_while(|ancestor| *ancestor != lp)
        .any(|node| is_function(node) && callback_role(node) != Some(Role::Callback))
}

/// The first line of the text, cut to `MAX_SHOWN` UTF-16 units the way the JS rule cuts it.
fn shown(text: &str, halves: Halves) -> String {
    let line = text.split('\n').next().unwrap_or_default();
    let units: Vec<u16> = line.encode_utf16().collect();
    if units.len() <= MAX_SHOWN {
        return line.to_string();
    }
    format!("{}...", halves.from_units(units[..KEPT_SHOWN].iter().copied()))
}

pub fn check(context: &mut Context) {
    let Some((view, _)) = context.estree else { return };
    let text = context.file.text;
    let mut found = Vec::new();
    for lp in view.nodes().filter(|node| LOOPS.contains(&node.kind())) {
        let (Some(name), Some(body)) = (climbing_name(lp), lp.node("body")) else {
            continue;
        };
        if reads_memo(body, &mut |argument| reads_name(argument, &name)) {
            continue;
        }
        let search = subtree_searches(body, &name)
            .into_iter()
            .find(|node| !(is_narrowed(lp, body, *node, &name) || in_nested_function(*node, lp)));
        if let Some(search) = search {
            let shown = shown(text_of(text, search_shown(search)), context.file.halves);
            found.push((search, format!(
                "This loop climbs from `{name}` towards the root and runs `{shown}` at every level, so one lookup costs depth times \
                 width, and near the root that is the whole document or file. Check the kind of the level first and \
                 search only the \
                 levels that can answer (`closest(selector)` for an element), or keep the answer per level."
            )));
        }
    }
    for (node, message) in found {
        context.report_range(RULE, node.start(), Some(node.end()), message);
    }
}
