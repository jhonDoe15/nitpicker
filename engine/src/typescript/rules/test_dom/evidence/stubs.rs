//! `stubbedGlobalOf` and `testApiNames`: calls and destructurings that replace a global of the page, which show the
//! file uses the DOM (`dom`) or may (`opaque`).
use super::modules::{bare, string_like};
use super::names::is_stubbable;
use crate::typescript::rules::support::view::{Node, View};
use std::collections::HashSet;

#[derive(Clone, Copy, PartialEq)]
pub enum Stub {
    Dom,
    Opaque,
}

const TEST_API_OBJECTS: [&str; 3] = ["vi", "vitest", "jest"];
const TEST_API_MODULES: [&str; 2] = ["vitest", "@jest/globals"];
const GLOBAL_OBJECTS: [&str; 4] = ["globalThis", "global", "self", "window"];
const TEST_API_STUBS: [&str; 2] = ["spyOn", "replaceProperty"];

/// `unwrappedExpression`: the expression under parentheses, `as`, `satisfies`, `<T>` and `!`.
pub fn unwrapped(mut node: Node) -> Node {
    while matches!(
        node.kind(),
        "TSAsExpression" | "TSTypeAssertion" | "TSSatisfiesExpression" | "TSNonNullExpression" | "ChainExpression"
    ) {
        match node.node("expression") {
            Some(inner) => node = inner,
            None => break,
        }
    }
    node
}

fn identifier_name(node: Node) -> Option<String> {
    node.is("Identifier")
        .then(|| node.name().map(|name| name.into_owned()))
        .flatten()
}

fn is_method_body(function: Node) -> bool {
    function.parent().is_some_and(|parent| {
        parent.is("MethodDefinition")
            || parent.is("TSAbstractMethodDefinition")
            || parent.is("Property") && (parent.flag("method") || parent.text("kind").as_deref() != Some("init"))
    })
}

/// How deep the compiler's tree has the node, which is not how deep ESTree has it: the compiler adds statement and
/// clause wrappers and leaves out the class body, chains and method function expressions.
fn declared_depth(node: Node) -> i32 {
    node.ancestors()
        .map(|ancestor| {
            1 + match ancestor.kind() {
                "ChainExpression" | "ClassBody" => -1,
                "VariableDeclaration" if !ancestor.parent().is_some_and(|parent| parent.kind().starts_with("For")) => 1,
                "ExportNamedDeclaration" | "ExportDefaultDeclaration"
                    if ancestor
                        .node("declaration")
                        .is_some_and(|inner| inner.kind().ends_with("Declaration")) =>
                {
                    -1
                }
                "ImportDeclaration" => 2,
                "SwitchCase" => 1,
                "TemplateLiteral" if !ancestor.nodes("expressions").is_empty() => 1,
                "FunctionExpression" if is_method_body(ancestor) => -1,
                _ => 0,
            }
        })
        .sum()
}

fn imported_alias(node: Node) -> Option<String> {
    let imported = node.node("imported")?;
    let name = if imported.is("Identifier") {
        imported.name().map(|name| name.into_owned())
    } else {
        string_like(Some(imported))
    }?;
    let declaration = node.parent()?;
    let from_test_module =
        string_like(declaration.node("source")).is_some_and(|source| TEST_API_MODULES.contains(&source.as_str()));
    (TEST_API_OBJECTS.contains(&name.as_str()) && from_test_module)
        .then(|| node.node("local").and_then(identifier_name))
        .flatten()
}

fn variable_alias(node: Node, names: &HashSet<String>) -> Option<String> {
    let name = identifier_name(node.node("id")?)?;
    let initializer = unwrapped(node.node("init")?);
    identifier_name(initializer)
        .filter(|source| names.contains(source))
        .map(|_| name)
}

/// `testApiNames`: `vi`, `vitest` and `jest`, and what the file imports or assigns them as, found level by level.
pub fn test_api_names(view: &View) -> HashSet<String> {
    let mut names: HashSet<String> = TEST_API_OBJECTS.iter().map(|name| name.to_string()).collect();
    let mut candidates: Vec<(i32, u32, Node)> = view
        .nodes()
        .filter(|node| node.is("ImportSpecifier") || node.is("VariableDeclarator"))
        .map(|node| (declared_depth(node), node.start(), node))
        .collect();
    candidates.sort_by_key(|(depth, start, _)| (*depth, *start));
    for (_, _, node) in candidates {
        let alias = if node.is("ImportSpecifier") {
            imported_alias(node)
        } else {
            variable_alias(node, &names)
        };
        names.extend(alias);
    }
    names
}

fn member_name(callee: Node, call: Node) -> Option<String> {
    if !bare(call, callee) {
        return None;
    }
    if callee.is("Identifier") {
        return identifier_name(callee);
    }
    if !callee.is("MemberExpression") {
        return None;
    }
    let property = callee.node("property")?;
    if callee.flag("computed") {
        string_like(Some(property))
    } else {
        property.name().map(|name| name.into_owned())
    }
}

fn owner_name(callee: Node, call: Node) -> Option<String> {
    if !callee.is("MemberExpression") || !bare(call, callee) {
        return None;
    }
    let owner = unwrapped(callee.node("object")?);
    if owner.is("Identifier") {
        return identifier_name(owner);
    }
    let dotted = owner.is("MemberExpression") && !owner.flag("computed");
    dotted
        .then(|| {
            owner
                .node("property")
                .and_then(|property| property.name())
                .map(|name| name.into_owned())
        })
        .flatten()
}

fn name_verdict(name: Option<&str>) -> Option<Stub> {
    match name {
        None => Some(Stub::Opaque),
        Some(name) => (is_stubbable(name) || name == "navigator").then_some(Stub::Dom),
    }
}

fn key_verdict(key: Option<Node>) -> Option<Stub> {
    let literal = unwrapped(key?);
    name_verdict(string_like(Some(literal)).as_deref())
}

fn combined(verdicts: &[Option<Stub>]) -> Option<Stub> {
    if verdicts.contains(&Some(Stub::Dom)) {
        Some(Stub::Dom)
    } else {
        verdicts.contains(&Some(Stub::Opaque)).then_some(Stub::Opaque)
    }
}

fn is_global_object(node: Option<Node>) -> bool {
    node.map(unwrapped)
        .and_then(identifier_name)
        .is_some_and(|name| GLOBAL_OBJECTS.contains(&name.as_str()))
}

fn property_verdict(property: Node) -> Option<Stub> {
    if !property.is("Property") || property.flag("computed") {
        return Some(Stub::Opaque);
    }
    let Some(key) = property.node("key") else {
        return Some(Stub::Opaque);
    };
    match key.kind() {
        "Identifier" => name_verdict(key.name().as_deref()),
        "Literal" => string_like(Some(key)).map_or(Some(Stub::Opaque), |text| name_verdict(Some(&text))),
        _ => Some(Stub::Opaque),
    }
}

fn property_verdicts(argument: Option<Node>) -> Vec<Option<Stub>> {
    let Some(literal) = argument.map(unwrapped) else {
        return Vec::new();
    };
    if !literal.is("ObjectExpression") {
        return vec![Some(Stub::Opaque)];
    }
    literal.nodes("properties").into_iter().map(property_verdict).collect()
}

fn keyed_stub(owner: &str, method: &str) -> bool {
    match owner {
        "Object" => method == "defineProperty",
        "Reflect" => matches!(method, "defineProperty" | "set"),
        _ => false,
    }
}

fn call_verdict(call: Node, apis: &HashSet<String>) -> Option<Stub> {
    let callee = call.node("callee")?;
    let method = member_name(callee, call);
    let owner = owner_name(callee, call);
    let arguments = call.list("arguments");
    let (target, second) = (
        arguments.first().copied().flatten(),
        arguments.get(1).copied().flatten(),
    );
    let from_test_api = owner.as_ref().is_none_or(|owner| apis.contains(owner));
    if method.as_deref() == Some("stubGlobal") && from_test_api {
        return key_verdict(target);
    }
    let (method, owner) = (method?, owner?);
    if !is_global_object(target) {
        return None;
    }
    if (apis.contains(&owner) && TEST_API_STUBS.contains(&method.as_str())) || keyed_stub(&owner, &method) {
        return key_verdict(second);
    }
    if owner == "Object" && matches!(method.as_str(), "defineProperties" | "assign") {
        return combined(&property_verdicts(second));
    }
    None
}

fn destructured_verdict(declarator: Node) -> Option<Stub> {
    let pattern = declarator.node("id").filter(|id| id.is("ObjectPattern"))?;
    if !is_global_object(declarator.node("init")) {
        return None;
    }
    let verdicts: Vec<Option<Stub>> = pattern
        .nodes("properties")
        .into_iter()
        .map(|element| {
            let key = element
                .node("key")
                .filter(|key| element.is("Property") && !element.flag("computed") && key.is("Identifier"));
            match key {
                Some(key) => name_verdict(key.name().as_deref()),
                None => Some(Stub::Opaque),
            }
        })
        .collect();
    combined(&verdicts)
}

pub fn stubbed_global_of(node: Node, apis: &HashSet<String>) -> Option<Stub> {
    match node.kind() {
        "CallExpression" => call_verdict(node, apis),
        "VariableDeclarator" => destructured_verdict(node),
        _ => None,
    }
}
