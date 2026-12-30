//! `no-untrimmed-request-text`: request text that reaches a search, filter or lookup without being trimmed, unless
//! the project trims request text in one place (the condition `no-global-trimmer`, which the caller answers from the
//! project files). Like the plugin rule it reads the TypeScript compiler's syntax tree. A field of a request object is
//! followed to its declaration where types are known.
mod bindings;
mod fields;
mod lookups;

use self::bindings::{Binding, declared_bindings, is_raw_request_text, is_trimming_assignment};
use self::fields::untrimmed_field;
use self::lookups::{is_identifier_name, reaches_lookup};
use super::request_inputs::bindings::{is_function_like, is_method_value};
use super::request_inputs::nest::is_parameter;
use super::request_inputs::order;
use super::request_inputs::tree::files::Files;
use super::request_inputs::tree::{T, Tree};
use crate::typescript::rules::Context;
use crate::typescript::rules::support::view::Node;
use std::collections::HashMap;

const RULE: &str = "no-untrimmed-request-text";

fn message(name: &str) -> String {
    format!(
        "{name} comes from the request untrimmed and reaches a lookup, so a padded value finds nothing. Call .trim() on it, or trim in one place: a global pipe, interceptor or middleware, a zod schema that trims (z.string().trim()), or a @Transform that trims the DTO field."
    )
}

/// The function-like node the compiler sees: a method's function stands for the method.
fn function_of(node: Node) -> Node {
    if is_method_value(node) {
        node.parent().unwrap_or(node)
    } else {
        node
    }
}

fn scope_of(node: Node<'_>) -> Node<'_> {
    if is_parameter(node) {
        return node.parent().map_or(node, function_of);
    }
    node.ancestors()
        .find(|ancestor| is_function_like(*ancestor) || ancestor.is("Program"))
        .unwrap_or(node)
}

fn is_trimmed(tree: &Tree, binding: &Binding, scope: Node) -> bool {
    scope
        .descendants()
        .into_iter()
        .any(|node| is_trimming_assignment(tree, node, &binding.name))
}

/// `usesOf`: the request field of the shallowest use that reaches a lookup.
fn used_field<'v>(
    tree: &Tree<'v>,
    binding: &Binding,
    scope: Node<'v>,
    known: &mut HashMap<u32, usize>,
) -> Option<String> {
    let reaches = |node: &Node<'v>| reaches_lookup(tree, T { node: *node, level: 0 });
    if let Some(field) = &binding.field {
        let is_value = |node: &Node<'v>| node.is("Identifier") && node.name().as_deref() == Some(binding.name.as_str());
        let used =
            !is_identifier_name(Some(field)) && scope.descendants().iter().any(|node| is_value(node) && reaches(node));
        return used.then(|| field.clone());
    }
    let mut reads: Vec<Node> = scope
        .descendants()
        .into_iter()
        .filter(|node| node.is("MemberExpression") && reaches(node))
        .collect();
    reads.sort_by_key(|node| (order::depth(tree, *node, known), node.start()));
    let is_plain =
        |node: &Node| !is_identifier_name(node.node("property").and_then(|property| property.name()).as_deref());
    reads
        .into_iter()
        .filter(is_plain)
        .find_map(|node| untrimmed_field(tree, node, &binding.name))
}

pub fn check(context: &mut Context) {
    let files = Files::default();
    let Some(tree) = Tree::of(context, &files) else { return };
    let mut known = HashMap::new();
    let mut found: Vec<(u32, u32, String)> = Vec::new();
    for node in tree.view.nodes() {
        for binding in declared_bindings(&tree, node) {
            let scope = scope_of(node);
            if is_trimmed(&tree, &binding, scope) {
                continue;
            }
            if let Some(field) = used_field(&tree, &binding, scope, &mut known) {
                let start = super::request_inputs::start_of(
                    &tree,
                    T {
                        node: binding.anchor,
                        level: 0,
                    },
                );
                found.push((start, binding.anchor.end(), field));
            }
        }
    }
    let mut direct: Vec<(u32, u32, String)> = tree
        .view
        .nodes()
        .filter(|node| node.is("MemberExpression") || node.is("CallExpression"))
        .filter_map(|node| {
            let t = T { node, level: 0 };
            let declared = tree
                .parent(t)
                .is_some_and(|parent| parent.node != node && parent.node.is("VariableDeclarator"));
            (is_raw_request_text(&tree, t) && reaches_lookup(&tree, t) && !declared)
                .then(|| (node.start(), node.end(), tree.text(t).to_string()))
        })
        .collect();
    direct.sort_by_key(|(start, end, _)| (*start, std::cmp::Reverse(*end)));
    found.extend(direct);
    let mut reported: Vec<u32> = Vec::new();
    for (start, end, name) in found {
        if !reported.contains(&start) {
            reported.push(start);
            let conditions = vec![("no-global-trimmer".to_string(), String::new())];
            context.report_when(RULE, start, Some(end), message(&name), conditions);
        }
    }
}
