//! The regions in which a resource is disposed when they end. Ported from `resource-regions.mts`.
use crate::typescript::rules::runtime::walk::name_of;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;

const DISPOSERS: &[&str] = &["close", "dispose", "destroy", "release", "disconnect", "end"];

pub struct ResourceRegion<'v> {
    pub variable: SymbolId,
    pub region: Node<'v>,
    pub owner: &'static str,
}

fn disposed_identifier(statement: Node) -> Option<Node> {
    if !statement.is("ExpressionStatement") {
        return None;
    }
    let expression = statement.node("expression")?;
    let expression = if expression.is("AwaitExpression") {
        expression.node("argument")?
    } else {
        expression
    };
    let callee = expression.node("callee").filter(|_| expression.is("CallExpression"))?;
    let object = callee.node("object").filter(|object| object.is("Identifier"))?;
    let disposes = callee.is("MemberExpression")
        && !callee.flag("computed")
        && name_of(callee.node("property")).is_some_and(|name| DISPOSERS.contains(&name.as_str()));
    disposes.then_some(object)
}

/// `usingRegions`: the block a `using` declaration disposes its variables at the end of.
pub fn using_regions<'v>(scopes: &Scopes, declaration: Node<'v>) -> Vec<ResourceRegion<'v>> {
    if !matches!(declaration.text("kind").as_deref(), Some("using" | "await using")) {
        return Vec::new();
    }
    let Some(region) = declaration.parent() else {
        return Vec::new();
    };
    declaration
        .nodes("declarations")
        .into_iter()
        .filter_map(|declarator| scopes.variable_named(declarator.node("id")?))
        .map(|variable| ResourceRegion {
            variable,
            region,
            owner: "using declaration",
        })
        .collect()
}

/// `finallyRegions`: the try block of a statement whose `finally` disposes a variable declared outside it.
pub fn finally_regions<'v>(scopes: &Scopes, statement: Node<'v>) -> Vec<ResourceRegion<'v>> {
    let (Some(finalizer), Some(block)) = (statement.node("finalizer"), statement.node("block")) else {
        return Vec::new();
    };
    finalizer
        .nodes("body")
        .into_iter()
        .filter_map(disposed_identifier)
        .filter_map(|identifier| scopes.variable_named(identifier))
        .filter(|variable| {
            !scopes
                .defs(*variable)
                .iter()
                .any(|definition| block.contains(definition.name))
        })
        .map(|variable| ResourceRegion {
            variable,
            region: block,
            owner: "finally block",
        })
        .collect()
}

/// The identifiers of a namespaced element name, `<r:x />`, which typescript-eslint references and oxc does not.
fn namespaced_parts<'v>(scopes: &Scopes<'_, 'v>, entry: &ResourceRegion<'v>) -> Vec<Node<'v>> {
    let name = scopes.name(entry.variable);
    entry
        .region
        .descendants()
        .into_iter()
        .filter(|node| node.is("JSXNamespacedName"))
        .filter(|node| {
            node.parent()
                .is_some_and(|parent| matches!(parent.kind(), "JSXOpeningElement" | "JSXClosingElement"))
        })
        .flat_map(|node| [node.node("namespace"), node.node("name")])
        .flatten()
        .filter(|part| part.is("JSXIdentifier") && part.name().as_deref() == Some(name))
        .filter(|part| scopes.variable_by_name(name, part.start()) == Some(entry.variable))
        .collect()
}

/// `referencesIn`: the identifiers that read or write the variable inside the region, declaration excluded.
pub fn references_in<'v>(scopes: &Scopes<'_, 'v>, entry: &ResourceRegion<'v>) -> Vec<Node<'v>> {
    let declared: Vec<Node> = scopes
        .defs(entry.variable)
        .into_iter()
        .map(|definition| definition.name)
        .collect();
    let mut found: Vec<Node> = scopes
        .references_with_types(entry.variable)
        .into_iter()
        .filter(|reference| !(reference.write && !reference.read && declared.contains(&reference.identifier)))
        .map(|reference| reference.identifier)
        .filter(|identifier| entry.region.contains(*identifier))
        .collect();
    found.extend(namespaced_parts(scopes, entry));
    found.sort_by_key(|identifier| identifier.start());
    found
}
