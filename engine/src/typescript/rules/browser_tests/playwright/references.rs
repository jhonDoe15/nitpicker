//! The scope questions of eslint-plugin-playwright: `dereference`, which follows a name to the value its scope last
//! gave it, and `resolveImportAlias`, the name an import renamed.
use super::string_value;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::{Node, View};
use std::collections::HashMap;

struct Given {
    scope: u32,
    /// Where the first reference whose parent is the node starts, the order of `scope.references`.
    at: u32,
    node: u32,
    declarator: bool,
}

/// For each name, the declarators and assignments that a reference of some scope has as its parent: a declarator of
/// the name with a value (or the left of a `for...in` or `for...of`), and an assignment to the name.
pub struct Givens {
    by_name: HashMap<String, Vec<Given>>,
}

fn declares(declarator: Node) -> bool {
    let looped = declarator
        .parent()
        .and_then(|declaration| declaration.parent().map(|statement| (declaration, statement)));
    declarator.node("init").is_some()
        || looped.is_some_and(|(declaration, statement)| {
            matches!(statement.kind(), "ForInStatement" | "ForOfStatement")
                && statement.node("left") == Some(declaration)
        })
}

impl Givens {
    pub fn of(view: &View) -> Givens {
        let mut by_name: HashMap<String, Vec<Given>> = HashMap::new();
        for node in view.nodes() {
            let (target, declarator) = match node.kind() {
                "VariableDeclarator" if declares(node) => (node.node("id"), true),
                "AssignmentExpression" => (node.node("left"), false),
                _ => continue,
            };
            let Some(target) = target.filter(|target| target.is("Identifier")) else {
                continue;
            };
            let Some(name) = target.name() else { continue };
            let given = Given {
                scope: referenced_from(target),
                at: target.start(),
                node: node.index,
                declarator,
            };
            by_name.entry(name.into_owned()).or_default().push(given);
        }
        for givens in by_name.values_mut() {
            givens.sort_by_key(|given| given.at);
        }
        Givens { by_name }
    }

    /// `dereference`: a node that is no identifier as it is; for an identifier, the right side of the last assignment
    /// to its name that ends before it, else the value of the first declarator of its name, both among the references
    /// of the scope it is in.
    pub fn dereference<'v>(&self, node: Option<Node<'v>>) -> Option<Node<'v>> {
        let node = node?;
        if !node.is("Identifier") {
            return Some(node);
        }
        let scope = scope_of(node);
        let givens = self.by_name.get(node.name()?.as_ref())?;
        let here = || {
            givens
                .iter()
                .filter(|given| given.scope == scope)
                .map(|given| (given, node.view.at(given.node)))
        };
        let assigned = here()
            .filter(|(given, assignment)| !given.declarator && node.start() >= assignment.end())
            .last();
        if let Some((_, assignment)) = assigned {
            return assignment.node("right");
        }
        let declared = here().find(|(given, _)| given.declarator);
        declared.and_then(|(_, declarator)| declarator.node("init"))
    }
}

/// `resolveImportAlias`: the name an import specifier imported, when the identifier refers to it under another name.
pub fn imported_name(scopes: &Scopes, identifier: Node) -> Option<String> {
    if !identifier.is("Identifier") {
        return None;
    }
    let symbol = scopes.referenced(identifier)?;
    let name = identifier.name()?;
    scopes.defs(symbol).into_iter().find_map(|definition| {
        let specifier = Some(definition.node)
            .filter(|node| definition.kind == DefKind::ImportBinding && node.is("ImportSpecifier"))?;
        let imported = string_value(specifier.node("imported"));
        (imported != name).then_some(imported)
    })
}

fn is_function(kind: &str) -> bool {
    matches!(
        kind,
        "FunctionDeclaration" | "FunctionExpression" | "ArrowFunctionExpression"
    )
}

fn lexical_head(node: Option<Node>) -> bool {
    node.is_some_and(|head| head.is("VariableDeclaration") && head.text("kind").as_deref() != Some("var"))
}

/// Whether ESLint's scope manager gives `holder` a scope; with `child`, whether a reference written in that child is
/// made in it: a `switch` makes its discriminant's references outside, a function its declared name's, a class
/// field's own scope holds only its value.
fn holds(holder: Node, child: Option<Node>) -> bool {
    let is = |key: &str| child.is_none() || holder.node(key) == child;
    match holder.kind() {
        "Program" | "CatchClause" | "StaticBlock" | "ClassExpression" => true,
        kind if is_function(kind) => !(kind == "FunctionDeclaration" && child.is_some() && is("id")),
        "BlockStatement" => !holder.parent().is_some_and(|parent| is_function(parent.kind())),
        "ForStatement" => lexical_head(holder.node("init")),
        "ForInStatement" | "ForOfStatement" => lexical_head(holder.node("left")),
        "SwitchStatement" => child.is_none() || !is("discriminant"),
        "ClassDeclaration" => child.is_none() || !is("id"),
        "PropertyDefinition" | "AccessorProperty" => child.is_some() && is("value"),
        "WithStatement" | "TSModuleDeclaration" => child.is_none() || is("body"),
        _ => false,
    }
}

/// The scope a reference is made in, as ESLint's scope manager makes it, named by the node that holds it.
fn referenced_from(node: Node) -> u32 {
    let mut child = node;
    for holder in node.ancestors() {
        if holds(holder, Some(child)) {
            return holder.index;
        }
        child = holder;
    }
    node.index
}

/// `getScope(node)`: the scope of the closest node, the node itself first, that has one; a class field's value is
/// named by its field, as `referenced_from` names it.
fn scope_of(node: Node) -> u32 {
    for at in std::iter::once(node).chain(node.ancestors()) {
        let parent = at.parent();
        if parent.is_some_and(|field| {
            matches!(field.kind(), "PropertyDefinition" | "AccessorProperty") && holds(field, Some(at))
        }) {
            return parent.map_or(at.index, |field| field.index);
        }
        if holds(at, None) {
            return at.index;
        }
    }
    node.index
}
