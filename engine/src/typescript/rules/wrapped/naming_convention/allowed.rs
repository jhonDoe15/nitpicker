//! Our filter on the upstream reports: a PascalCase schema constant (derived from zod, valibot or yup, or from an
//! imported PascalCase schema through a derivation method) and a PascalCase component parameter are allowed.
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;

const COMPONENT_TYPES: [&str; 6] = [
    "ComponentType",
    "FC",
    "FunctionComponent",
    "ComponentClass",
    "ElementType",
    "JSXElementConstructor",
];
const MAX_SCHEMA_DEPTH: usize = 4;
const SCHEMA_DERIVATIONS: [&str; 16] = [
    "extend",
    "safeExtend",
    "merge",
    "omit",
    "pick",
    "partial",
    "required",
    "strict",
    "array",
    "optional",
    "nullable",
    "refine",
    "superRefine",
    "transform",
    "pipe",
    "brand",
];
const WRAPPERS: [&str; 7] = [
    "TSNonNullExpression",
    "TSAsExpression",
    "TSSatisfiesExpression",
    "TSTypeAssertion",
    "TSInstantiationExpression",
    "ChainExpression",
    "AwaitExpression",
];

fn is_pascal_case(name: &str) -> bool {
    let mut characters = name.chars();
    characters.next().is_some_and(|first| first.is_ascii_uppercase())
        && characters.all(|character| character.is_ascii_alphanumeric())
}

fn next_link(node: Node) -> Option<Node> {
    match node.kind() {
        "CallExpression" => node.node("callee"),
        "MemberExpression" => node.node("object"),
        "TSAsExpression" | "TSSatisfiesExpression" if WRAPPERS.contains(&node.kind()) => node.node("expression"),
        _ => None,
    }
}

fn chain_root(expression: Node) -> Node {
    let mut current = expression;
    while let Some(next) = next_link(current) {
        current = next;
    }
    current
}

fn is_schema_library(source: &str) -> bool {
    ["zod", "valibot", "yup"].iter().any(|library| {
        source
            .strip_prefix(library)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    })
}

/// `variableNamed`: the name looked up along the scopes from the identifier's, types included.
fn variable_named(scopes: &Scopes, identifier: Node) -> Option<SymbolId> {
    scopes.variable_by_name(&identifier.name()?, identifier.start())
}

fn is_schema_library_binding(scopes: &Scopes, identifier: Node) -> bool {
    let Some(symbol) = variable_named(scopes, identifier) else {
        return false;
    };
    scopes.defs(symbol).iter().any(|definition| {
        let declaration = definition.node.parent();
        definition.kind == DefKind::ImportBinding
            && declaration.is_some_and(|declaration| {
                declaration.is("ImportDeclaration")
                    && declaration
                        .node("source")
                        .and_then(|source| source.text("value"))
                        .is_some_and(|source| is_schema_library(&source))
            })
    })
}

fn first_method(root: Node) -> Option<String> {
    let member = root.parent().filter(|member| {
        member.is("MemberExpression") && member.node("object") == Some(root) && !member.flag("computed")
    })?;
    let call = member
        .parent()
        .filter(|call| call.is("CallExpression") && call.node("callee") == Some(member))?;
    let _ = call;
    member.node("property")?.name().map(|name| name.into_owned())
}

fn imported_schema_derivation(scopes: &Scopes, root: Node) -> bool {
    let imported = root.name().is_some_and(|name| is_pascal_case(&name))
        && variable_named(scopes, root).is_some_and(|symbol| {
            scopes
                .defs(symbol)
                .iter()
                .any(|definition| definition.kind == DefKind::ImportBinding)
        });
    imported && first_method(root).is_some_and(|method| SCHEMA_DERIVATIONS.contains(&method.as_str()))
}

fn is_schema_constant(identifier: Node, scopes: &Scopes) -> bool {
    let mut pending = vec![identifier];
    let mut at = 0;
    while let Some(current) = pending.get(at).copied() {
        at += 1;
        let declarator = current
            .parent()
            .filter(|declarator| declarator.is("VariableDeclarator") && declarator.node("id") == Some(current));
        let root = declarator
            .and_then(|declarator| declarator.node("init"))
            .map(chain_root);
        let Some(root) = root.filter(|root| root.is("Identifier")) else {
            return false;
        };
        if pending.len() > MAX_SCHEMA_DEPTH {
            return false;
        }
        if is_schema_library_binding(scopes, root) {
            return true;
        }
        let base = variable_named(scopes, root).and_then(|symbol| {
            scopes
                .defs(symbol)
                .into_iter()
                .find(|definition| definition.kind == DefKind::Variable)
        });
        let Some(base) = base else {
            return imported_schema_derivation(scopes, root);
        };
        let constant = base
            .node
            .parent()
            .and_then(|declaration| declaration.text("kind"))
            .as_deref()
            == Some("const");
        if constant && !pending.contains(&base.name) {
            pending.push(base.name);
        }
    }
    false
}

fn type_name(identifier: Node) -> Option<String> {
    let annotation = crate::typescript::rules::support::nodes::unparenthesized_type(
        identifier.node("typeAnnotation")?.node("typeAnnotation")?,
    );
    if !annotation.is("TSTypeReference") {
        return None;
    }
    let name = annotation.node("typeName")?;
    let name = if name.is("TSQualifiedName") {
        name.node("right")?
    } else {
        name
    };
    name.name().map(|name| name.into_owned())
}

fn is_component_parameter(identifier: Node) -> bool {
    let listed = identifier
        .parent()
        .is_some_and(|parent| parent.has("params") && parent.list("params").contains(&Some(identifier)));
    let component = type_name(identifier).is_some_and(|name| COMPONENT_TYPES.contains(&name.as_str()))
        || identifier.name().is_some_and(|name| name.ends_with("Component"));
    listed && component
}

pub fn is_allowed(node: Node, scopes: &Scopes) -> bool {
    if !node.is("Identifier") || !node.name().is_some_and(|name| is_pascal_case(&name)) {
        return false;
    }
    is_schema_constant(node, scopes) || is_component_parameter(node)
}
