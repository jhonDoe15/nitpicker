//! `no-aggregate-package-for-one-member`: loading a whole tool package (`typescript-eslint`) to use one member that
//! ships as its own package.
use crate::engine::nodes::highest;
use crate::typescript::rules::Context;
use crate::typescript::rules::security_values::{resolve_constant, string_value, variable_of};
use crate::typescript::rules::support::nodes::name_of;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use std::collections::BTreeSet;

const RULE: &str = "no-aggregate-package-for-one-member";
const WRAPPERS: [&str; 2] = ["AwaitExpression", "TSAsExpression"];

type Members = Option<BTreeSet<String>>;

fn replacement(package: &str, member: &str) -> Option<&'static str> {
    match (package, member) {
        ("typescript-eslint", "parser") => Some("@typescript-eslint/parser"),
        ("typescript-eslint", "plugin") => Some("@typescript-eslint/eslint-plugin"),
        _ => None,
    }
}

fn is_require(scopes: &Scopes, callee: Node) -> bool {
    if name_of(Some(callee)).as_deref() == Some("require") {
        return true;
    }
    let made = if callee.is("CallExpression") {
        Some(callee)
    } else {
        resolve_constant(scopes, Some(callee))
    };
    made.is_some_and(|made| {
        made.is("CallExpression") && name_of(made.node("callee")).as_deref() == Some("createRequire")
    })
}

/// `wrappedExpression` for the wrappers this rule looks through.
fn wrapped(node: Node) -> Option<Node> {
    if !WRAPPERS.contains(&node.kind()) {
        return None;
    }
    if node.is("AwaitExpression") {
        node.node("argument")
    } else {
        node.node("expression")
    }
}

fn outermost(node: Node) -> Node {
    highest(node, Node::parent, |parent, current| wrapped(*parent) == Some(*current))
}
fn member_of(identifier: Node) -> Option<String> {
    let parent = identifier.parent()?;
    let assigned = parent
        .parent()
        .is_some_and(|holder| holder.is("AssignmentExpression") && holder.node("left") == Some(parent));
    let read = parent.is("MemberExpression")
        && parent.node("object") == Some(identifier)
        && !parent.flag("computed")
        && !assigned;
    if read { name_of(parent.node("property")) } else { None }
}

fn binding_members(scopes: &Scopes, id: Node) -> Members {
    let references = variable_of(scopes, id)
        .map(|variable| scopes.references_with_types(variable))
        .unwrap_or_default();
    references
        .iter()
        .filter(|reference| reference.identifier != id)
        .map(|reference| member_of(reference.identifier))
        .collect()
}

fn pattern_members(pattern: Node) -> Members {
    pattern
        .list("properties")
        .into_iter()
        .map(|property| {
            property
                .filter(|property| property.is("Property") && !property.flag("computed"))
                .and_then(|property| name_of(property.node("key")))
        })
        .collect()
}

fn loaded_members(scopes: &Scopes, load: Node) -> Members {
    let outer = outermost(load);
    if let Some(member) = member_of(outer) {
        return Some(BTreeSet::from([member]));
    }
    let declarator = outer.parent().filter(|parent| parent.is("VariableDeclarator"))?;
    let id = declarator.node("id")?;
    if id.is("ObjectPattern") {
        return pattern_members(id);
    }
    if id.is("Identifier") {
        binding_members(scopes, id)
    } else {
        None
    }
}

fn import_members(scopes: &Scopes, node: Node) -> Members {
    let mut members = BTreeSet::new();
    for specifier in node.nodes("specifiers") {
        if specifier.is("ImportSpecifier") {
            if specifier.text("importKind").as_deref() == Some("type") {
                continue;
            }
            members.insert(name_of(specifier.node("imported")).unwrap_or_else(|| "undefined".to_string()));
            continue;
        }
        members.extend(binding_members(scopes, specifier.node("local")?)?);
    }
    Some(members)
}

fn message(name: &str, member: &str, replacement: &str) -> String {
    format!(
        "This loads '{name}', which loads every part of the tool, to use only its '{member}'. Load '{replacement}' instead (resolved from the location of '{name}' when it is not a direct dependency); loading the whole package costs about half a CPU second more each time."
    )
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let mut found = Vec::new();
    for node in view.nodes() {
        let name = match node.kind() {
            "CallExpression" => {
                let arguments = node.list("arguments");
                let required =
                    node.node("callee").is_some_and(|callee| is_require(scopes, callee)) && arguments.len() == 1;
                if required { string_value(arguments[0]) } else { None }
            }
            "ImportExpression" => string_value(node.node("source")),
            "ImportDeclaration" if node.text("importKind").as_deref() != Some("type") => node
                .node("source")
                .and_then(|source| source.text("value"))
                .map(|value| value.into_owned()),
            _ => None,
        };
        let Some(name) = name.filter(|name| name == "typescript-eslint") else {
            continue;
        };
        let members = if node.is("ImportDeclaration") {
            import_members(scopes, node)
        } else {
            loaded_members(scopes, node)
        };
        let Some(members) = members.filter(|members| members.len() == 1) else {
            continue;
        };
        for member in &members {
            if let Some(replacement) = replacement(&name, member) {
                found.push((node.start(), node.end(), message(&name, member, replacement)));
            }
        }
    }
    for (start, end, message) in found {
        context.report_range(RULE, start, Some(end), message);
    }
}
