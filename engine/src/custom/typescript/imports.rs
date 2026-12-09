//! `imports`: whether a node names something a module exports, through renamed and namespace imports and through
//! `const` aliases, by the file's scopes rather than by its text.
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;

/// How many `const` aliases are followed from a name to the import it comes from.
const ALIASES: usize = 4;

/// The module and the exported name (`default`, `*` for the namespace) a node stands for, if it stands for one; a
/// member of a namespace or of a default import stands for the export of that name.
fn resolve(scopes: &Scopes, node: Node, depth: usize) -> Option<(String, String)> {
    match node.kind() {
        "Identifier" | "JSXIdentifier" => named(scopes, node, depth),
        "MemberExpression" | "JSXMemberExpression" => {
            let (module, name) = resolve(scopes, node.node("object")?, depth)?;
            let property = static_name(node)?;
            (name == "*" || name == "default").then_some((module, property))
        }
        "ChainExpression" | "TSNonNullExpression" | "TSAsExpression" | "TSSatisfiesExpression" | "ParenthesizedExpression" => {
            resolve(scopes, node.node("expression")?, depth)
        }
        "JSXOpeningElement" | "JSXElement" => resolve(scopes, node.node("name").or_else(|| node.node("openingElement"))?, depth),
        _ => None,
    }
}

fn static_name(member: Node) -> Option<String> {
    let property = member.node("property")?;
    if member.flag("computed") {
        return string(property);
    }
    property.name().map(|name| name.to_string())
}

fn string(node: Node) -> Option<String> {
    node.is("Literal").then(|| node.text("value")).flatten().map(|text| text.into_owned())
}

fn named(scopes: &Scopes, identifier: Node, depth: usize) -> Option<(String, String)> {
    let shorthand_key = identifier.parent().is_some_and(|parent| parent.is("Property") && parent.flag("shorthand") && parent.node("key") == Some(identifier));
    if shorthand_key {
        return None;
    }
    let symbol = scopes.referenced(identifier)?;
    scopes.defs(symbol).into_iter().find_map(|def| match def.kind {
        DefKind::ImportBinding => imported(def.node),
        DefKind::Variable if depth < ALIASES => aliased(scopes, def.node, def.name, depth),
        _ => None,
    })
}

/// What an import specifier brings in: its module and the name it is exported as.
fn imported(specifier: Node) -> Option<(String, String)> {
    let name = match specifier.kind() {
        "ImportDefaultSpecifier" => "default".to_string(),
        "ImportNamespaceSpecifier" => "*".to_string(),
        "ImportSpecifier" => {
            let imported = specifier.node("imported")?;
            imported.name().map(|name| name.to_string()).or_else(|| string(imported))?
        }
        "TSImportEqualsDeclaration" => {
            let reference = specifier.node("moduleReference").filter(|reference| reference.is("TSExternalModuleReference"))?;
            return Some((string(reference.node("expression")?)?, "*".to_string()));
        }
        _ => return None,
    };
    let declaration = specifier.parent().filter(|parent| parent.is("ImportDeclaration"))?;
    Some((string(declaration.node("source")?)?, name))
}

/// `const name = <something imported>`: the alias stands for what its value stands for.
fn aliased(scopes: &Scopes, declarator: Node, name: Node, depth: usize) -> Option<(String, String)> {
    let constant = declarator.parent().is_some_and(|declaration| declaration.text("kind").as_deref() == Some("const"));
    if !constant || declarator.node("id") != Some(name) {
        return None;
    }
    resolve(scopes, declarator.node("init")?, depth + 1)
}

/// The module and exported name the node stands for, if it stands for one; a call, `new` or tagged template
/// stands for what it calls.
pub fn stands_for(scopes: &Scopes, node: Node) -> Option<(String, String)> {
    let callee = match node.kind() {
        "CallExpression" | "NewExpression" => node.node("callee"),
        "TaggedTemplateExpression" => node.node("tag"),
        _ => Some(node),
    };
    resolve(scopes, callee?, 0)
}

/// Whether the node stands for `name` of `module`, or for anything of it when no name is given.
pub fn matches(scopes: &Scopes, node: Node, module: &str, name: Option<&str>) -> bool {
    stands_for(scopes, node).is_some_and(|(found, exported)| found == module && name.is_none_or(|name| name == exported))
}
