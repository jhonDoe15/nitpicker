//! `process-options-mutations.mts`: whether the options object a call is given may have been changed before it.
use super::keys::variable_scope;
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::runtime::catch_names::{defs_of, variable_references};
use crate::typescript::rules::runtime::globals::is_built_in;
use crate::typescript::rules::support::scope::DefKind;
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;
use std::collections::HashSet;

const WRAPPERS: [&str; 3] = ["TSAsExpression", "TSSatisfiesExpression", "TSNonNullExpression"];
const HANDING_OVER: [&str; 4] = ["ReturnStatement", "ArrowFunctionExpression", "Property", "ArrayExpression"];

fn is_wrapper(node: Option<Node>) -> bool {
    node.is_some_and(|node| WRAPPERS.contains(&node.kind()))
}

fn unwrapped(node: Node) -> Node {
    let mut current = node;
    while is_wrapper(Some(current)) {
        match current.node("expression") {
            Some(inner) => current = inner,
            None => break,
        }
    }
    current
}

fn through_members(identifier: Node) -> Node {
    let mut node = identifier;
    while let Some(parent) = node.parent() {
        let member = parent.is("MemberExpression") && parent.node("object") == Some(node);
        let wrapper = is_wrapper(Some(parent)) && parent.node("expression") == Some(node);
        if !(member || wrapper) {
            break;
        }
        node = parent;
    }
    node
}

fn alias_of(identifier: Node) -> Option<Node> {
    let mut value = identifier;
    while let Some(parent) = value.parent().filter(|parent| is_wrapper(Some(*parent))) {
        value = parent;
    }
    let parent = value.parent().filter(|parent| parent.is("VariableDeclarator") && parent.node("init") == Some(value))?;
    let id = parent.node("id").filter(|id| id.is("Identifier"))?;
    let declaration = parent.parent()?;
    (declaration.text("kind").as_deref() == Some("const")).then_some(id)
}

fn can_mutate(identifier: Node) -> bool {
    let Some(parent) = through_members(identifier).parent() else { return false };
    match parent.kind() {
        "AssignmentExpression" | "UpdateExpression" | "CallExpression" | "NewExpression" => true,
        "UnaryExpression" => parent.text("operator").as_deref() == Some("delete"),
        kind => HANDING_OVER.contains(&kind),
    }
}

fn initializer_aliases<'v>(env: Env<'_, '_, 'v>, symbol: SymbolId) -> Vec<Node<'v>> {
    let definitions = defs_of(env.scopes, symbol);
    let Some(definition) = definitions.first().filter(|definition| definition.kind == DefKind::Variable) else { return Vec::new() };
    definition.node.node("init").map(unwrapped).filter(|init| init.is("Identifier")).into_iter().collect()
}

fn is_initialization(env: Env<'_, '_, '_>, symbol: SymbolId, identifier: Node) -> bool {
    defs_of(env.scopes, symbol).iter().any(|definition| definition.kind == DefKind::Variable && definition.name == identifier)
}

fn inspect_references<'v>(env: Env<'_, '_, 'v>, symbol: SymbolId, call: Node<'v>) -> (bool, Vec<Node<'v>>) {
    let mut aliases = initializer_aliases(env, symbol);
    let call_scope = variable_scope(call);
    for reference in variable_references(env, call, symbol) {
        let name = reference.identifier;
        let after_call = variable_scope(name) == call_scope && name.start() >= call.start();
        if is_initialization(env, symbol, name) || after_call {
            continue;
        }
        if let Some(alias) = alias_of(name) {
            aliases.push(alias);
        } else if can_mutate(name) {
            return (true, aliases);
        }
    }
    (false, aliases)
}

/// The references of a built-in global the file does not declare, which ESLint's scope manager keeps as a variable of
/// the global scope.
fn inspect_global<'v>(env: Env<'_, '_, 'v>, name: &str, call: Node<'v>) -> (bool, Vec<Node<'v>>) {
    let mut aliases = Vec::new();
    let call_scope = variable_scope(call);
    for identifier in env.scopes.through(name) {
        if variable_scope(identifier) == call_scope && identifier.start() >= call.start() {
            continue;
        }
        if let Some(alias) = alias_of(identifier) {
            aliases.push(alias);
        } else if can_mutate(identifier) {
            return (true, aliases);
        }
    }
    (false, aliases)
}

/// `optionsMayChange`: whether the variable an options argument names, or one it was copied from, is written,
/// passed on or handed out before the call.
pub fn options_may_change<'v>(env: Env<'_, '_, 'v>, node: Option<Node<'v>>, call: Node<'v>) -> bool {
    let Some(initial) = node.map(unwrapped).filter(|initial| initial.is("Identifier")) else { return false };
    let mut pending = vec![initial];
    let mut visited = HashSet::new();
    let mut visited_globals = HashSet::new();
    let mut index = 0;
    while index < pending.len() {
        let identifier = pending[index];
        index += 1;
        let Some(name) = identifier.name() else { continue };
        let Some(symbol) = env.scopes.variable_by_name(&name, identifier.start()) else {
            if is_built_in(&name) && visited_globals.insert(name.to_string()) {
                let (mutated, aliases) = inspect_global(env, &name, call);
                if mutated {
                    return true;
                }
                pending.extend(aliases);
            }
            continue;
        };
        if !visited.insert(symbol) {
            continue;
        }
        let (mutated, aliases) = inspect_references(env, symbol, call);
        if mutated {
            return true;
        }
        pending.extend(aliases);
    }
    false
}
