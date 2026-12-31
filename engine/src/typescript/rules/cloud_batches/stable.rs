use super::super::patterns::syntax::{constant_initializer, resolve_constant, unwrapped};
use super::super::support::scope::Scopes;
use super::super::support::view::Node;
use super::super::writes::syntax::member_name;
use oxc_semantic::SymbolId;
use std::collections::HashSet;

const MAX_BINDINGS: usize = 64;

#[derive(Clone, Copy)]
enum Purpose<'v> {
    Instance(Node<'v>),
    Constructor,
    Namespace,
}

fn constructs(node: Node) -> bool {
    let Some(parent) = node.parent() else { return false };
    if parent.is("NewExpression") && parent.node("callee") == Some(node) {
        return true;
    }
    parent.is("MemberExpression")
        && parent.node("object") == Some(node)
        && member_name(parent).as_deref() == Some("from")
        && parent
            .parent()
            .is_some_and(|call| call.is("CallExpression") && call.node("callee") == Some(parent))
}

fn member_use(node: Node, purpose: Purpose) -> bool {
    match purpose {
        Purpose::Namespace => constructs(node),
        Purpose::Constructor => {
            member_name(node).as_deref() == Some("from")
                && node
                    .parent()
                    .is_some_and(|call| call.is("CallExpression") && call.node("callee") == Some(node))
        }
        Purpose::Instance(_) => {
            member_name(node).as_deref() == Some("send")
                && node.parent().is_none_or(|use_site| {
                    !["AssignmentExpression", "UpdateExpression", "UnaryExpression"].contains(&use_site.kind())
                })
        }
    }
}

fn references(scopes: &Scopes, node: Node, purpose: Purpose, seen: &mut HashSet<SymbolId>) -> bool {
    let Some(symbol) = scopes.variable_named(node) else {
        return false;
    };
    if seen.contains(&symbol) {
        return true;
    }
    if seen.len() >= MAX_BINDINGS {
        return false;
    }
    seen.insert(symbol);
    let definitions = scopes.defs(symbol);
    let [definition] = definitions.as_slice() else {
        return false;
    };
    scopes.references(symbol).iter().all(|reference| {
        if reference.as_type || reference.identifier == definition.name {
            return true;
        }
        if reference.write {
            return false;
        }
        let name = reference.identifier;
        let Some(parent) = name.parent() else { return false };
        if matches!(purpose, Purpose::Instance(allowed) if parent == allowed)
            && parent.nodes("arguments").first() == Some(&name)
        {
            return true;
        }
        if parent.is("VariableDeclarator") && parent.node("init") == Some(name) {
            return parent
                .node("id")
                .is_some_and(|id| references(scopes, id, purpose, seen));
        }
        if matches!(purpose, Purpose::Constructor) && constructs(name) {
            return true;
        }
        parent.is("MemberExpression") && parent.node("object") == Some(name) && member_use(parent, purpose)
    })
}

fn unchanged_inner(scopes: &Scopes, node: Node, purpose: Purpose, seen: &mut HashSet<SymbolId>) -> bool {
    let node = unwrapped(node);
    if !node.is("Identifier") {
        return true;
    }
    if scopes.variable_named(node).is_some_and(|symbol| seen.contains(&symbol)) {
        return true;
    }
    references(scopes, node, purpose, seen)
        && constant_initializer(scopes, node, 0).is_none_or(|value| unchanged_inner(scopes, value, purpose, seen))
}

pub fn unchanged(scopes: &Scopes, node: Node, allowed: Node) -> bool {
    unchanged_inner(scopes, node, Purpose::Instance(allowed), &mut HashSet::new())
}

pub fn constructor(scopes: &Scopes, node: Node) -> bool {
    let node = unwrapped(node);
    let resolved = resolve_constant(scopes, node);
    let (root, purpose) = if resolved.is("MemberExpression") {
        if node.is("Identifier") && !unchanged_inner(scopes, node, Purpose::Constructor, &mut HashSet::new()) {
            return false;
        }
        let Some(owner) = resolved.node("object") else {
            return false;
        };
        (owner, Purpose::Namespace)
    } else {
        (node, Purpose::Constructor)
    };
    unchanged_inner(scopes, root, purpose, &mut HashSet::new())
}
