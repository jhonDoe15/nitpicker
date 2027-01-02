//! The statements of one body in the order of its code: what each local holds, joined where paths meet. A loop body
//! is taken once, and a path that returns or throws takes no part in what follows.
use crate::engine::source::named_children;
use std::collections::HashMap;
use tree_sitter::Node;

pub type State<V> = HashMap<String, V>;

pub trait Domain<'t> {
    type Value: Clone;

    /// What an expression leaves behind; sinks and stores inside it are taken on the way.
    fn value(&mut self, node: Node<'t>, state: &mut State<Self::Value>) -> Self::Value;
    fn join(&self, left: &Self::Value, right: &Self::Value) -> Self::Value;
    /// A variable a declaration or a loop introduces, with what it starts as.
    fn declare(&mut self, name: Node<'t>, value: Option<Self::Value>, state: &mut State<Self::Value>);
}

fn merge<'t, D: Domain<'t>>(domain: &D, paths: Vec<Option<State<D::Value>>>) -> Option<State<D::Value>> {
    let mut paths = paths.into_iter().flatten();
    let mut joined = paths.next()?;
    for path in paths {
        for (name, value) in path {
            match joined.get_mut(&name) {
                Some(held) => *held = domain.join(held, &value),
                None => {
                    joined.insert(name, value);
                }
            }
        }
    }
    Some(joined)
}

/// The state after a statement, `None` when no path goes on.
pub fn walk<'t, D: Domain<'t>>(domain: &mut D, node: Node<'t>, mut state: State<D::Value>) -> Option<State<D::Value>> {
    match node.kind() {
        "block" | "constructor_body" | "switch_block_statement_group" | "labeled_statement" => {
            sequence(domain, named_children(node), state)
        }
        "local_variable_declaration" | "field_declaration" => {
            for declarator in named_children(node) {
                if declarator.kind() != "variable_declarator" {
                    continue;
                }
                let value = declarator
                    .child_by_field_name("value")
                    .map(|value| domain.value(value, &mut state));
                if let Some(name) = declarator.child_by_field_name("name") {
                    domain.declare(name, value, &mut state);
                }
            }
            Some(state)
        }
        "if_statement" => {
            condition(domain, node, &mut state);
            let then = branch(domain, node.child_by_field_name("consequence"), state.clone());
            let other = branch(domain, node.child_by_field_name("alternative"), state);
            merge(domain, vec![then, other])
        }
        "while_statement" | "for_statement" | "enhanced_for_statement" => repeated(domain, node, state),
        "do_statement" => {
            let after = branch(domain, node.child_by_field_name("body"), state);
            after.map(|mut after| {
                condition(domain, node, &mut after);
                after
            })
        }
        "switch_expression" => switch(domain, node, state),
        "try_statement" | "try_with_resources_statement" => guarded(domain, node, state),
        "return_statement" | "throw_statement" => {
            for part in named_children(node) {
                domain.value(part, &mut state);
            }
            None
        }
        "break_statement" | "continue_statement" | "line_comment" | "block_comment" => Some(state),
        kind if kind.ends_with("_declaration") => Some(state),
        "expression_statement" | "yield_statement" | "assert_statement" => {
            for part in named_children(node) {
                domain.value(part, &mut state);
            }
            Some(state)
        }
        "synchronized_statement" => {
            let body = node.child_by_field_name("body");
            for part in named_children(node) {
                if Some(part) != body {
                    domain.value(part, &mut state);
                }
            }
            branch(domain, body, state)
        }
        "explicit_constructor_invocation" => {
            domain.value(node, &mut state);
            Some(state)
        }
        _ => {
            domain.value(node, &mut state);
            Some(state)
        }
    }
}

pub fn sequence<'t, D: Domain<'t>>(
    domain: &mut D,
    statements: Vec<Node<'t>>,
    state: State<D::Value>,
) -> Option<State<D::Value>> {
    statements
        .into_iter()
        .try_fold(state, |state, statement| walk(domain, statement, state))
}

fn branch<'t, D: Domain<'t>>(
    domain: &mut D,
    node: Option<Node<'t>>,
    state: State<D::Value>,
) -> Option<State<D::Value>> {
    match node {
        Some(node) => walk(domain, node, state),
        None => Some(state),
    }
}

fn condition<'t, D: Domain<'t>>(domain: &mut D, node: Node<'t>, state: &mut State<D::Value>) {
    if let Some(condition) = node.child_by_field_name("condition") {
        domain.value(condition, state);
    }
}

fn repeated<'t, D: Domain<'t>>(domain: &mut D, node: Node<'t>, mut state: State<D::Value>) -> Option<State<D::Value>> {
    let mut cursor = node.walk();
    for init in node.children_by_field_name("init", &mut cursor) {
        match init.kind() {
            "local_variable_declaration" => state = walk(domain, init, state.clone()).unwrap_or(state),
            _ => {
                domain.value(init, &mut state);
            }
        }
    }
    condition(domain, node, &mut state);
    if let Some(over) = node.child_by_field_name("value") {
        domain.value(over, &mut state);
    }
    if let Some(name) = node.child_by_field_name("name") {
        domain.declare(name, None, &mut state);
    }
    let mut inside = branch(domain, node.child_by_field_name("body"), state.clone());
    if let Some(inside) = inside.as_mut() {
        let mut cursor = node.walk();
        for update in node.children_by_field_name("update", &mut cursor) {
            domain.value(update, inside);
        }
    }
    merge(domain, vec![Some(state), inside])
}

fn switch<'t, D: Domain<'t>>(domain: &mut D, node: Node<'t>, mut state: State<D::Value>) -> Option<State<D::Value>> {
    condition(domain, node, &mut state);
    let Some(body) = node.child_by_field_name("body") else {
        return Some(state);
    };
    let mut ends = Vec::new();
    let mut complete = false;
    for case in named_children(body) {
        let parts = named_children(case);
        complete |= parts
            .iter()
            .any(|part| part.kind() == "switch_label" && part.named_child_count() == 0);
        let statements = parts.into_iter().filter(|part| part.kind() != "switch_label").collect();
        ends.push(sequence(domain, statements, state.clone()));
    }
    if !complete {
        ends.push(Some(state));
    }
    merge(domain, ends)
}

fn guarded<'t, D: Domain<'t>>(domain: &mut D, node: Node<'t>, mut state: State<D::Value>) -> Option<State<D::Value>> {
    if let Some(resources) = node.child_by_field_name("resources") {
        for resource in named_children(resources) {
            let value = resource
                .child_by_field_name("value")
                .map(|value| domain.value(value, &mut state));
            if let Some(name) = resource.child_by_field_name("name") {
                domain.declare(name, value, &mut state);
            }
        }
    }
    let body = branch(domain, node.child_by_field_name("body"), state.clone());
    let caught = merge(domain, vec![Some(state.clone()), body.clone()]).unwrap_or(state);
    let mut ends = vec![body];
    let mut last = None;
    for part in named_children(node) {
        match part.kind() {
            "catch_clause" => ends.push(branch(domain, part.child_by_field_name("body"), caught.clone())),
            "finally_clause" => last = part.named_child(0),
            _ => {}
        }
    }
    let joined = merge(domain, ends);
    match (last, joined) {
        (Some(last), Some(joined)) => walk(domain, last, joined),
        (Some(last), None) => {
            walk(domain, last, caught);
            None
        }
        (None, joined) => joined,
    }
}
