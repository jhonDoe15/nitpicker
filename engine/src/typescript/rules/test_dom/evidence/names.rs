//! The names a file declares, where an identifier is only a name, and the globals only a page has.
use crate::typescript::rules::support::view::{Node, View};
use std::borrow::Cow;
use std::collections::HashSet;
use std::sync::LazyLock;

const LISTED: &str = include_str!("dom_globals.txt");

static DOM: LazyLock<HashSet<&'static str>> =
    LazyLock::new(|| LISTED.lines().filter(|name| !name.starts_with('?')).collect());
static STUBBABLE: LazyLock<HashSet<&'static str>> =
    LazyLock::new(|| LISTED.lines().map(|name| name.trim_start_matches('?')).collect());

pub fn is_dom_global(name: &str) -> bool {
    DOM.contains(name)
}

pub fn is_stubbable(name: &str) -> bool {
    STUBBABLE.contains(name)
}

fn add_binding(pattern: Node, names: &mut HashSet<String>) {
    match pattern.kind() {
        "Identifier" => names.extend(pattern.name().map(Cow::into_owned)),
        "AssignmentPattern" => pattern
            .node("left")
            .into_iter()
            .for_each(|left| add_binding(left, names)),
        "RestElement" => pattern
            .node("argument")
            .into_iter()
            .for_each(|argument| add_binding(argument, names)),
        "TSParameterProperty" => pattern
            .node("parameter")
            .into_iter()
            .for_each(|parameter| add_binding(parameter, names)),
        "ObjectPattern" => {
            for property in pattern.nodes("properties") {
                let element = if property.is("Property") {
                    property.node("value")
                } else {
                    Some(property)
                };
                if let Some(element) = element {
                    add_binding(element, names);
                }
            }
        }
        "ArrayPattern" => pattern
            .nodes("elements")
            .into_iter()
            .for_each(|element| add_binding(element, names)),
        _ => {}
    }
}

/// `declaredNames`: the identifiers that name a variable, parameter, function, class, import or enum anywhere.
pub fn declared_names(view: &View) -> HashSet<String> {
    let mut names = HashSet::new();
    for node in view.nodes() {
        let mut named: Vec<Node> = match node.kind() {
            "VariableDeclarator" => node.node("id").into_iter().collect(),
            "CatchClause" => node.node("param").into_iter().collect(),
            "FunctionDeclaration" | "TSDeclareFunction" | "ClassDeclaration" | "TSEnumDeclaration" => {
                node.node("id").into_iter().collect()
            }
            "ImportDefaultSpecifier" | "ImportNamespaceSpecifier" | "ImportSpecifier" => {
                node.node("local").into_iter().collect()
            }
            "TSIndexSignature" => node.nodes("parameters"),
            _ => Vec::new(),
        };
        named.extend(node.nodes("params"));
        for pattern in named {
            add_binding(pattern, &mut names);
        }
    }
    names
}

/// Whether a qualified name is the name of a namespace, which the compiler writes as nested namespaces.
fn declares_module(name: Node) -> bool {
    name.ancestors()
        .find(|ancestor| !ancestor.is("TSQualifiedName"))
        .is_some_and(|ancestor| ancestor.is("TSModuleDeclaration"))
}

/// `isNamePosition`: the identifier names a property, label, member or specifier and refers to no variable.
pub fn is_name_position(node: Node) -> bool {
    let Some(parent) = node.parent() else { return false };
    let at = |field: &str| parent.node(field) == Some(node);
    match parent.kind() {
        "MemberExpression" => !parent.flag("computed") && at("property"),
        "TSQualifiedName" => at("right") && !declares_module(parent),
        "Property" => !parent.flag("computed") && !parent.flag("shorthand") && at("key"),
        "MethodDefinition"
        | "PropertyDefinition"
        | "AccessorProperty"
        | "TSAbstractMethodDefinition"
        | "TSAbstractPropertyDefinition"
        | "TSAbstractAccessorProperty" => !parent.flag("computed") && at("key"),
        "TSEnumMember" => at("id"),
        "ImportSpecifier" | "ExportSpecifier" => true,
        "LabeledStatement" => at("label"),
        _ => false,
    }
}
