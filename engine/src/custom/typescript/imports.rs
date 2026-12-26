//! `imports`: whether a node names something a module exports, through renamed and namespace imports, `require()`
//! calls, destructuring and aliases that are never assigned again, by the file's scopes rather than by its text.
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;
use std::borrow::Cow;

/// How many aliases are followed from a name to the import it comes from.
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
        "ChainExpression"
        | "TSNonNullExpression"
        | "TSAsExpression"
        | "TSSatisfiesExpression"
        | "ParenthesizedExpression" => resolve(scopes, node.node("expression")?, depth),
        "CallExpression" => required(scopes, node),
        "JSXOpeningElement" | "JSXElement" => resolve(
            scopes,
            node.node("name").or_else(|| node.node("openingElement"))?,
            depth,
        ),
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
    node.is("Literal")
        .then(|| node.text("value"))
        .flatten()
        .map(Cow::into_owned)
}

/// `require('m')` of the global `require`: the module's `module.exports`, which an ES import of it gets as its
/// default export.
fn required(scopes: &Scopes, call: Node) -> Option<(String, String)> {
    let callee = call
        .node("callee")
        .filter(|callee| callee.is("Identifier") && callee.name().as_deref() == Some("require"))?;
    let [argument] = call.nodes("arguments")[..] else {
        return None;
    };
    if scopes.referenced(callee).is_some() || call.flag("optional") {
        return None;
    }
    Some((string(argument)?, "default".to_string()))
}

fn named(scopes: &Scopes, identifier: Node, depth: usize) -> Option<(String, String)> {
    let shorthand_key = identifier.parent().is_some_and(|parent| {
        parent.is("Property") && parent.flag("shorthand") && parent.node("key") == Some(identifier)
    });
    if shorthand_key {
        return None;
    }
    let symbol = scopes.referenced(identifier)?;
    scopes.defs(symbol).into_iter().find_map(|def| match def.kind {
        DefKind::ImportBinding => imported(def.node),
        DefKind::Variable if depth < ALIASES => aliased(scopes, symbol, def.node, def.name, depth),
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
            imported
                .name()
                .map(|name| name.to_string())
                .or_else(|| string(imported))?
        }
        "TSImportEqualsDeclaration" => {
            let reference = specifier
                .node("moduleReference")
                .filter(|reference| reference.is("TSExternalModuleReference"))?;
            return Some((string(reference.node("expression")?)?, "*".to_string()));
        }
        _ => return None,
    };
    let declaration = specifier.parent().filter(|parent| parent.is("ImportDeclaration"))?;
    Some((string(declaration.node("source")?)?, name))
}

/// `const name = <something imported>`, or a `let` or `var` never assigned again: the alias stands for what its
/// value stands for. `const { create } = <namespace or default import>` stands for the export `create`.
fn aliased(scopes: &Scopes, symbol: SymbolId, declarator: Node, name: Node, depth: usize) -> Option<(String, String)> {
    let constant = declarator
        .parent()
        .is_some_and(|declaration| declaration.text("kind").as_deref() == Some("const"));
    if !constant && !assigned_once(scopes, symbol) {
        return None;
    }
    let init = declarator.node("init")?;
    let id = declarator.node("id")?;
    if id == name {
        return resolve(scopes, init, depth + 1);
    }
    let property = name.parent().filter(|property| property.is("Property"))?;
    if property.node("value").map(|value| value.start()) != Some(name.start()) {
        return None;
    }
    if property.parent() != Some(id) || !id.is("ObjectPattern") {
        return None;
    }
    let key = property.node("key")?;
    let key = if property.flag("computed") {
        string(key)?
    } else {
        key.name().map(Cow::into_owned).or_else(|| string(key))?
    };
    let (module, exported) = resolve(scopes, init, depth + 1)?;
    (exported == "*" || exported == "default").then_some((module, key))
}

/// Whether a `let` or `var` is written only where it is declared, and declared once.
fn assigned_once(scopes: &Scopes, symbol: SymbolId) -> bool {
    scopes.defs(symbol).len() == 1
        && scopes
            .references(symbol)
            .iter()
            .filter(|reference| reference.write)
            .count()
            == 1
}

/// The module and exported name the node stands for, if it stands for one; a call, `new` or tagged template
/// stands for what it calls, and `require('m')` for the module.
pub fn stands_for(scopes: &Scopes, node: Node) -> Option<(String, String)> {
    let callee = match node.kind() {
        "CallExpression" | "NewExpression" => node.node("callee"),
        "TaggedTemplateExpression" => node.node("tag"),
        _ => Some(node),
    };
    let resolved = if node.is("CallExpression") {
        required(scopes, node)
    } else {
        None
    };
    resolved.or_else(|| resolve(scopes, callee?, 0))
}

/// Whether the node stands for `name` of `module`, or for anything of it when no name is given.
pub fn matches(scopes: &Scopes, node: Node, module: &str, name: Option<&str>) -> bool {
    stands_for(scopes, node)
        .is_some_and(|(found, exported)| found == module && name.is_none_or(|name| name == exported))
}
