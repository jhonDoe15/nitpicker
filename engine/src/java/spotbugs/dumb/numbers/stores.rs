//! Which stores of a local variable reach a use, as SpotBugs tracks values in locals.
use super::super::super::Context;
use super::super::super::observed::{BODIES, always_before};
use super::values::operator;
use crate::engine::source::{ancestor, named_children, parent, walk};
use crate::java::helpers::has_modifier;
use crate::java::types::expr::Binding;
use tree_sitter::Node;

const DEPTH: usize = 6;

const LOOPS: &[&str] = &["while_statement", "do_statement", "for_statement", "enhanced_for_statement"];

fn loop_start(usage: Node, store: Node, body: Node) -> Option<usize> {
    let mut above = parent(usage);
    let mut start = None;
    while let Some(node) = above.filter(|node| node.id() != body.id()) {
        if LOOPS.contains(&node.kind()) && node.end_byte() >= store.end_byte() {
            start = Some(node.start_byte());
        }
        above = parent(node);
    }
    start
}

/// The stores a local variable gets before a use, from the last one that always runs, and those later in a loop
/// around the use: the declarator or assignment itself, so that a compound assignment keeps its operator.
pub fn stores<'t>(context: &Context, usage: Node<'t>, name: &str) -> Vec<Node<'t>> {
    let Some(body) = ancestor(usage, BODIES) else { return Vec::new() };
    let floor = |store: Node<'t>| always_before(store, usage, body).then(|| store.start_byte());
    reach(usage, &writes(context, body, name), body, &floor, covering(context, usage, body, name))
}

/// Every declarator with a value, assignment and update of a name in a body, in the order they are written.
pub fn writes<'t>(context: &Context, body: Node<'t>, name: &str) -> Vec<Node<'t>> {
    let mut found = Vec::new();
    walk(body, |node| {
        let writes = match node.kind() {
            "variable_declarator" => node.child_by_field_name("name").is_some_and(|declared| context.text(declared) == name) && node.child_by_field_name("value").is_some(),
            "assignment_expression" => node.child_by_field_name("left").is_some_and(|left| left.kind() == "identifier" && context.text(left) == name),
            "update_expression" => crate::engine::source::named_children(node).iter().any(|part| part.kind() == "identifier" && context.text(*part) == name),
            _ => false,
        };
        if writes {
            found.push(node);
        }
    });
    found
}

/// Which of the writes of a local reach a use, as `stores` counts them.
pub fn reaching<'t>(usage: Node<'t>, writes: &[Node<'t>], body: Node<'t>) -> Vec<Node<'t>> {
    reaching_from(usage, writes, body, &|store| always_before(store, usage, body).then(|| store.start_byte()))
}

/// `reaching` with the caller's own idea of a write that always runs: `floor` gives the position from which the writes
/// reach the use (a write's own start, or the start of the `if`/`else` that stores on both sides), or `None` when it is conditional.
pub fn reaching_from<'t>(usage: Node<'t>, writes: &[Node<'t>], body: Node<'t>, floor: &dyn Fn(Node<'t>) -> Option<usize>) -> Vec<Node<'t>> {
    reach(usage, writes, body, floor, None)
}

fn reach<'t>(usage: Node<'t>, writes: &[Node<'t>], body: Node<'t>, floor: &dyn Fn(Node<'t>) -> Option<usize>, cover: Option<Node<'t>>) -> Vec<Node<'t>> {
    let mut found: Vec<(usize, Node)> = Vec::new();
    for node in writes.iter().copied() {
        let at = if node.end_byte() <= usage.start_byte() { Some(node.start_byte()) } else { loop_start(usage, node, body) };
        if let Some(at) = at {
            found.push((at, node));
        }
    }
    found.sort_by_key(|(at, _)| *at);
    let mut start = found.iter().filter(|(_, store)| store.end_byte() <= usage.start_byte()).filter_map(|(_, store)| floor(*store)).max().unwrap_or(0);
    if let Some((inside, _)) = cover.and_then(|cover| found.iter().find(|(_, store)| store.start_byte() >= cover.start_byte())) {
        start = start.max(*inside);
    }
    found.into_iter().filter(|(at, _)| *at >= start).map(|(_, node)| node).collect()
}

/// The last `if`/`else`, `switch` with a `default` or `try` before a use that gives the local a value on every path
/// through it, so that the stores before it no longer reach the use.
fn covering<'t>(context: &Context, usage: Node<'t>, body: Node<'t>, name: &str) -> Option<Node<'t>> {
    let mut best: Option<Node> = None;
    walk(body, |node| {
        let compound = matches!(node.kind(), "if_statement" | "switch_expression" | "switch_statement" | "try_statement");
        if compound && node.end_byte() <= usage.start_byte() && best.is_none_or(|b| node.end_byte() >= b.end_byte()) && always_before(node, usage, body) && stores_on_every_path(context, node, name) {
            best = Some(node);
        }
    });
    best
}

fn plain_store(context: &Context, node: Node, name: &str) -> bool {
    let named = |field: &str| node.child_by_field_name(field).is_some_and(|left| left.kind() == "identifier" && context.text(left) == name);
    match node.kind() {
        "assignment_expression" => named("left") && operator(context, node) == "=",
        "variable_declarator" => node.child_by_field_name("name").is_some_and(|declared| context.text(declared) == name) && node.child_by_field_name("value").is_some(),
        _ => false,
    }
}

/// Whether every path through a statement ends having stored the local with `=` or an initializer. Conservative: a
/// `break` or `continue` that is not the last statement of its block voids the answer.
fn stores_on_every_path(context: &Context, node: Node, name: &str) -> bool {
    match node.kind() {
        "expression_statement" | "local_variable_declaration" => named_children(node).iter().any(|part| plain_store(context, *part, name) || part.kind() == "variable_declarator" && plain_store(context, *part, name)),
        "block" | "switch_block_statement_group" => sequence(context, &named_children(node), name),
        "if_statement" => {
            let (Some(then), Some(other)) = (node.child_by_field_name("consequence"), node.child_by_field_name("alternative")) else { return false };
            stores_on_every_path(context, then, name) && stores_on_every_path(context, other, name)
        }
        "switch_expression" | "switch_statement" => {
            let Some(block) = node.child_by_field_name("body") else { return false };
            let groups: Vec<Node> = named_children(block).into_iter().filter(|group| group.kind() == "switch_block_statement_group").collect();
            let default = groups.iter().any(|group| named_children(*group).iter().any(|label| label.kind() == "switch_label" && context.text(*label).trim() == "default"));
            let last = groups.last().copied();
            default && named_children(block).iter().all(|group| group.kind() == "switch_block_statement_group") && groups.iter().all(|group| {
                let parts: Vec<Node> = named_children(*group).into_iter().filter(|part| part.kind() != "switch_label").collect();
                let falls_through = Some(*group) != last && parts.last().is_none_or(|part| !matches!(part.kind(), "break_statement" | "return_statement" | "throw_statement"));
                falls_through && parts.iter().all(|part| part.kind() != "break_statement" && !has_jump(*part)) || sequence(context, &parts, name)
            })
        }
        "try_statement" => {
            if node.child_by_field_name("resources").is_some() {
                return false;
            }
            let Some(body) = node.child_by_field_name("body") else { return false };
            let finally = named_children(node).into_iter().find(|part| part.kind() == "finally_clause").and_then(|clause| named_children(clause).into_iter().find(|part| part.kind() == "block"));
            if finally.is_some_and(|block| stores_on_every_path(context, block, name)) {
                return true;
            }
            let catches: Vec<Node> = named_children(node).into_iter().filter(|part| part.kind() == "catch_clause").collect();
            let first = named_children(body).into_iter().next();
            // A first statement that cannot throw is stored before any catch can see the local.
            let safe = first.is_some_and(|first| first.kind() == "expression_statement" && named_children(first).iter().any(|part| plain_store(context, *part, name) && part.child_by_field_name("right").is_some_and(|value| matches!(value.kind(), "identifier" | "decimal_integer_literal" | "character_literal"))));
            let catches_store = catches.iter().all(|clause| clause.child_by_field_name("body").is_some_and(|block| stores_on_every_path(context, block, name)));
            stores_on_every_path(context, body, name) && (safe || catches_store)
        }
        _ => false,
    }
}

/// A run of statements stores the local on every path when one of them does, with no jump out before it.
fn sequence(context: &Context, parts: &[Node], name: &str) -> bool {
    for (at, part) in parts.iter().enumerate() {
        if stores_on_every_path(context, *part, name) {
            return true;
        }
        let last = at + 1 == parts.len();
        if has_jump(*part) && !(last && matches!(part.kind(), "break_statement")) {
            return false;
        }
    }
    false
}

fn has_jump(node: Node) -> bool {
    let mut found = false;
    walk(node, |part| found |= matches!(part.kind(), "break_statement" | "continue_statement"));
    found
}

pub fn local(context: &Context, node: Node) -> bool {
    node.kind() == "identifier" && matches!(context.resolver.binding(node, context.text(node)), Some(Binding::Local(_)))
}

/// Whether every value a local holds at a use has a property; a store `x op= v` is judged as `x op v`.
pub fn held(context: &Context, node: Node, depth: usize, test: &dyn Fn(Node, usize) -> bool) -> bool {
    if depth > DEPTH || !local(context, node) {
        return false;
    }
    let held = stores(context, node, context.text(node));
    !held.is_empty() && held.iter().all(|store| match store.kind() {
        "variable_declarator" => store.child_by_field_name("value").is_some_and(|value| test(value, depth + 1)),
        "assignment_expression" if operator(context, *store) == "=" => store.child_by_field_name("right").is_some_and(|value| test(value, depth + 1)),
        _ => test(*store, depth + 1),
    })
}

/// Whether a field read in a constructor, an initializer or a field initializer was given a value by an initializer
/// that runs before it.
pub fn initialized(context: &Context, node: Node) -> bool {
    let Some((_, field)) = super::super::super::fields::field_key(context, node) else { return false };
    let mut at = parent(node);
    while let Some(around) = at {
        let class = parent(around).filter(|class| class.kind() == "class_body");
        let wanted = match around.kind() {
            "lambda_expression" | "method_declaration" | "class_body" => return false,
            "static_initializer" => Some(true),
            "constructor_declaration" => Some(false),
            "block" if class.is_some() => Some(false),
            "field_declaration" if class.is_some() => Some(has_modifier(around, "static")),
            _ => None,
        };
        if let (Some(statics), Some(class)) = (wanted, class) {
            let anywhere = around.kind() == "constructor_declaration";
            return declarators(class).into_iter().any(|(declaration, declarator)| {
                let named = declarator.child_by_field_name("name").is_some_and(|name| context.text(name) == field);
                let early = anywhere || declarator.end_byte() <= node.start_byte();
                named && early && declarator.child_by_field_name("value").is_some() && has_modifier(declaration, "static") == statics
            });
        }
        at = parent(around);
    }
    false
}

fn declarators<'t>(class: Node<'t>) -> Vec<(Node<'t>, Node<'t>)> {
    let fields = named_children(class).into_iter().filter(|member| member.kind() == "field_declaration");
    fields.flat_map(|field| named_children(field).into_iter().filter(|part| part.kind() == "variable_declarator").map(move |part| (field, part))).collect()
}
