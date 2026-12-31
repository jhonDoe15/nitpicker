use super::super::patterns::syntax::unwrapped;
use super::super::support::scope::Scopes;
use super::super::support::view::Node;
use super::super::writes::syntax::{member_name, static_key};
use oxc_semantic::SymbolId;
use std::collections::HashSet;

const MAX_ALIASES: usize = 32;
const MAX_STEPS: usize = 128;

struct Flow {
    seen: HashSet<SymbolId>,
    remaining: usize,
}

fn wrapped(node: Node) -> Node {
    let mut value = node;
    while let Some(parent) = value.parent() {
        if unwrapped(parent) == value || parent.is("AwaitExpression") {
            value = parent;
        } else {
            break;
        }
    }
    value
}

fn local(scopes: &Scopes, id: Node, flow: &mut Flow) -> bool {
    let Some(symbol) = scopes.variable_named(id) else {
        return false;
    };
    if flow.seen.len() >= MAX_ALIASES || !flow.seen.insert(symbol) {
        return false;
    }
    let references = scopes.references(symbol);
    references.into_iter().all(|reference| {
        if reference.as_type || reference.identifier == id {
            return true;
        }
        reference.read && !reference.write && value_discarded(scopes, reference.identifier, flow)
    })
}

fn pattern(scopes: &Scopes, id: Node, flow: &mut Flow) -> bool {
    if id.is("Identifier") {
        return local(scopes, id, flow);
    }
    if !id.is("ObjectPattern") {
        return false;
    }
    id.nodes("properties").into_iter().all(|property| {
        let Some(key) = static_key(property).filter(|_| property.is("Property")) else {
            return false;
        };
        if key == "$metadata" {
            return true;
        }
        let Some(value) = property.node("value") else {
            return false;
        };
        scopes.variable_named(value).is_some_and(|symbol| {
            scopes
                .references(symbol)
                .iter()
                .all(|reference| !reference.read || reference.as_type)
        })
    })
}

fn value_discarded(scopes: &Scopes, node: Node, flow: &mut Flow) -> bool {
    if flow.remaining == 0 {
        return false;
    }
    flow.remaining -= 1;
    let value = wrapped(node);
    let Some(parent) = value.parent() else { return false };
    match parent.kind() {
        "ExpressionStatement" => true,
        "UnaryExpression" if parent.text("operator").as_deref() == Some("void") => true,
        "VariableDeclarator" if parent.node("init") == Some(value) => {
            let exported = parent
                .parent()
                .and_then(|declaration| declaration.parent())
                .is_some_and(|statement| statement.is("ExportNamedDeclaration"));
            !exported && parent.node("id").is_some_and(|id| pattern(scopes, id, flow))
        }
        "MemberExpression" if parent.node("object") == Some(value) => {
            let Some(name) = member_name(parent) else { return false };
            if name == "catch" {
                return parent
                    .parent()
                    .filter(|call| call.is("CallExpression") && call.node("callee") == Some(parent))
                    .is_some_and(|call| value_discarded(scopes, call, flow));
            }
            name == "$metadata"
        }
        _ => false,
    }
}

pub fn discarded(scopes: &Scopes, call: Node) -> bool {
    value_discarded(
        scopes,
        call,
        &mut Flow {
            seen: HashSet::new(),
            remaining: MAX_STEPS,
        },
    )
}
