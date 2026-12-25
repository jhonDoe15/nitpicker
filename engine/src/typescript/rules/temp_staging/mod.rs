//! The rules about projects and configs staged in a temporary folder: `require-moved-tsconfig-type-roots` and
//! `require-staged-parent-node-modules`. Here, `temp-paths`: what a path resolves to through constants, path steps
//! and awaits, and whether it lies in a folder from `tmpdir()` or `mkdtemp()`.
mod staged_modules;
mod tools;
mod type_roots;

use crate::typescript::rules::handlers::walk::enclosing_function;
use crate::typescript::rules::patterns::syntax::callee_name_of;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::{Node, Value};
use oxc_semantic::SymbolId;
use std::collections::HashSet;

use crate::typescript::rules::support::nodes::unwrap;
pub use staged_modules::check as require_staged_parent_node_modules;
pub use type_roots::check as require_moved_tsconfig_type_roots;

const MAX_DEPTH: usize = 8;
const MAX_RESOLVE_DEPTH: usize = 8;
const TYPE_WRAPPERS: &[&str] = &[
    "TSAsExpression",
    "TSSatisfiesExpression",
    "TSNonNullExpression",
    "TSTypeAssertion",
];
const TEMP_CREATORS: [&str; 3] = ["tmpdir", "mkdtemp", "mkdtempSync"];
const PATH_STEPS: [&str; 5] = ["join", "resolve", "normalize", "realpath", "realpathSync"];

/// `nameOfCall`: the called name of a call, empty for anything else.
pub fn name_of_call(node: Node) -> String {
    if !node.is("CallExpression") {
        return String::new();
    }
    node.node("callee").and_then(callee_name_of).unwrap_or_default()
}

/// `findVariable(context, node, node.name)`: the name looked up along the scopes from the one at the node.
pub fn find_variable(scopes: &Scopes, node: Node) -> Option<SymbolId> {
    scopes.find_by_name(&node.name()?, node)
}

fn constant_initializer<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>, depth: usize) -> Option<Node<'v>> {
    if !node.is("Identifier") || depth > MAX_RESOLVE_DEPTH {
        return None;
    }
    let definitions = scopes.defs(find_variable(scopes, node)?);
    let [definition] = definitions.as_slice() else {
        return None;
    };
    let constant = definition.kind == DefKind::Variable
        && definition
            .node
            .parent()
            .and_then(|declaration| declaration.text("kind"))
            .as_deref()
            == Some("const")
        && definition.node.node("id").is_some_and(|id| id.is("Identifier"));
    if constant { definition.node.node("init") } else { None }
}

/// `resolveConstant(context, node, depth)`: `const` identifiers followed to their initializers, the depth counted
/// on from `depth`.
pub fn resolve_from<'v>(scopes: &Scopes<'_, 'v>, node: Option<Node<'v>>, depth: usize) -> Option<Node<'v>> {
    let mut current = unwrap(node?, TYPE_WRAPPERS);
    let mut step = 0;
    while let Some(next) = constant_initializer(scopes, current, depth + step) {
        current = unwrap(next, TYPE_WRAPPERS);
        step += 1;
    }
    Some(current)
}

/// `resolvedValues`: each value reached from a node, its operands followed breadth first up to a depth.
pub fn resolved_values<'v>(
    scopes: &Scopes<'_, 'v>,
    node: Node<'v>,
    operands_of: impl Fn(Node<'v>) -> Vec<Node<'v>>,
    max_depth: usize,
) -> Vec<Node<'v>> {
    let mut pending = vec![(node, 0)];
    let mut seen = HashSet::new();
    let mut values = Vec::new();
    let mut index = 0;
    while index < pending.len() {
        let (item, depth) = pending[index];
        index += 1;
        let value = if seen.contains(&item.index) || depth > max_depth {
            None
        } else {
            resolve_from(scopes, Some(item), depth)
        };
        seen.insert(item.index);
        let Some(value) = value else { continue };
        values.push(value);
        pending.extend(operands_of(value).into_iter().map(|part| (part, depth + 1)));
    }
    values
}

fn temp_operands(value: Node) -> Vec<Node> {
    if value.is("AwaitExpression") {
        return value.node("argument").into_iter().collect();
    }
    if value.is("TemplateLiteral") {
        return value.nodes("expressions");
    }
    if value.is("BinaryExpression") {
        return value.node("left").into_iter().chain(value.node("right")).collect();
    }
    if value.is("ConditionalExpression") {
        return value
            .node("consequent")
            .into_iter()
            .chain(value.node("alternate"))
            .collect();
    }
    if value.is("CallExpression") && PATH_STEPS.contains(&name_of_call(value).as_str()) {
        value.nodes("arguments")
    } else {
        Vec::new()
    }
}

/// `inTemp`: the path is built on a folder from `tmpdir()`, `mkdtemp()` or `mkdtempSync()`.
pub fn in_temp(scopes: &Scopes, node: Node) -> bool {
    resolved_values(scopes, node, temp_operands, MAX_DEPTH)
        .into_iter()
        .any(|value| value.is("CallExpression") && TEMP_CREATORS.contains(&name_of_call(value).as_str()))
}

/// `scopeOf`: the enclosing function, or the program.
pub fn scope_of<'v>(node: Node<'v>, program: Node<'v>) -> Node<'v> {
    enclosing_function(node).unwrap_or(program)
}

fn key_is(property: Node, name: &str) -> bool {
    let Some(key) = property.node("key") else { return false };
    if key.is("Literal") {
        return matches!(key.get("value"), Value::Text(..)) && key.text("value").as_deref() == Some(name);
    }
    !property.flag("computed") && key.name().as_deref() == Some(name)
}

/// `propertyNamed`: the first property of an object literal with that key.
pub fn property_named<'v>(object: Node<'v>, name: &str) -> Option<Node<'v>> {
    object
        .nodes("properties")
        .into_iter()
        .find(|property| property.is("Property") && key_is(*property, name))
}
