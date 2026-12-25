//! `no-handwritten-boundary-guard`: a type guard or `typeof`/`in` narrowing over `unknown` input, an overload
//! implementation that returns `unknown` or `any`, and `JSON.parse` whose result no schema parses.
use super::instanceof_guards::is_narrowed_by_instanceof;
use super::schema_receivers::{Library, Receivers};
use crate::typescript::rules::Context;
use crate::typescript::rules::support::nodes::unparenthesized_type;

use crate::typescript::rules::comments::jsdoc;
use crate::typescript::rules::security_values::defs;
use crate::typescript::rules::support::scope::DefKind;
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::rules::urls::values::SPACE;
use regex::Regex;
use std::sync::LazyLock;

const RULE: &str = "no-handwritten-boundary-guard";
pub const PARAMETER_OWNERS: [&str; 10] = [
    "FunctionDeclaration",
    "FunctionExpression",
    "ArrowFunctionExpression",
    "TSDeclareFunction",
    "TSEmptyBodyFunctionExpression",
    "TSFunctionType",
    "TSConstructorType",
    "TSMethodSignature",
    "TSCallSignatureDeclaration",
    "TSConstructSignatureDeclaration",
];

static TYPE_PREDICATE: LazyLock<Regex> = LazyLock::new(|| {
    let word = "[0-9A-Za-z_$]";
    Regex::new(&format!(
        r"(?s)^(?:asserts{SPACE}+{word}+(?:{SPACE}+is{SPACE}.+)?|{word}+{SPACE}+is{SPACE}.+)$"
    ))
    .expect("pattern")
});

fn annotation_of(node: Node) -> Option<Node> {
    node.node("typeAnnotation")
        .and_then(|annotation| annotation.node("typeAnnotation"))
        .map(unparenthesized_type)
}

fn is_untyped_input(kind: Option<Node>) -> bool {
    let mut current = kind;
    while let Some(node) = current {
        let record = node.is("TSTypeReference")
            && node.node("typeName").and_then(|name| name.name()).as_deref() == Some("Record");
        let value = node
            .node("typeArguments")
            .and_then(|arguments| arguments.nodes("params").get(1).copied())
            .filter(|_| record);
        match value {
            Some(value) => current = Some(unparenthesized_type(value)),
            None => break,
        }
    }
    current.is_some_and(|leaf| match leaf.kind() {
        "TSTypeLiteral" => leaf.nodes("members").is_empty(),
        kind => matches!(kind, "TSUnknownKeyword" | "TSAnyKeyword" | "TSObjectKeyword"),
    })
}

fn owner_of(node: Node) -> Option<Node> {
    node.ancestors()
        .find(|ancestor| PARAMETER_OWNERS.contains(&ancestor.kind()))
}

fn predicate_input_type(predicate: Node) -> Option<Node> {
    let wanted = predicate.node("parameterName").and_then(|name| name.name());
    let parameter = owner_of(predicate)?
        .list("params")
        .into_iter()
        .flatten()
        .find(|candidate| candidate.name() == wanted)?;
    if parameter.is("TSParameterProperty") {
        None
    } else {
        annotation_of(parameter)
    }
}

fn is_inside_predicate(node: Node) -> bool {
    owner_of(node)
        .and_then(|owner| owner.node("returnType"))
        .and_then(|returned| returned.node("typeAnnotation"))
        .is_some_and(|kind| kind.is("TSTypePredicate"))
}

fn is_typeof_object(node: Node) -> bool {
    let (Some(left), Some(right)) = (node.node("left"), node.node("right")) else {
        return false;
    };
    let (typeof_side, literal) = if left.is("UnaryExpression") {
        (left, right)
    } else {
        (right, left)
    };
    typeof_side.is("UnaryExpression")
        && typeof_side.text("operator").as_deref() == Some("typeof")
        && literal.is("Literal")
        && literal.text("value").as_deref() == Some("object")
        && matches!(literal.get("value"), Value::Text(..))
}

fn narrowed_identifier(node: Node) -> Option<Node> {
    let operator = node.text("operator")?;
    if operator == "in" {
        let left = node.node("left")?;
        let string = left.is("Literal") && matches!(left.get("value"), Value::Text(..));
        return node.node("right").filter(|_| string);
    }
    if !matches!(operator.as_ref(), "===" | "!==" | "==" | "!=") || !is_typeof_object(node) {
        return None;
    }
    [node.node("left"), node.node("right")]
        .into_iter()
        .flatten()
        .find(|side| side.is("UnaryExpression"))?
        .node("argument")
}

fn statements_of(node: Option<Node>) -> Vec<Node> {
    node.filter(|node| matches!(node.kind(), "Program" | "BlockStatement" | "TSModuleBlock"))
        .map(|node| node.nodes("body"))
        .unwrap_or_default()
}

fn is_overload_cast(node: Node) -> bool {
    let returned = node
        .node("returnType")
        .and_then(|returned| returned.node("typeAnnotation"))
        .map(unparenthesized_type);
    if !returned.is_some_and(|kind| kind.is("TSUnknownKeyword") || kind.is("TSAnyKeyword")) {
        return false;
    }
    let parent = node.parent();
    let holder = if parent.is_some_and(|parent| parent.is("ExportNamedDeclaration")) {
        parent.and_then(|parent| parent.parent())
    } else {
        parent
    };
    let name = node.node("id").and_then(|id| id.name());
    statements_of(holder).into_iter().any(|statement| {
        let exported = statement.is("ExportNamedDeclaration") || statement.is("ExportDefaultDeclaration");
        let declaration = if exported {
            statement.node("declaration").unwrap_or(statement)
        } else {
            statement
        };
        declaration.is("TSDeclareFunction") && declaration.node("id").and_then(|id| id.name()) == name
    })
}

fn is_json_call(node: Node, object: &str, method: &str) -> bool {
    let Some(callee) = node.node("callee").filter(|callee| callee.is("MemberExpression")) else {
        return false;
    };
    let named = |key: &str, name: &str| {
        callee
            .node(key)
            .is_some_and(|part| part.is("Identifier") && part.name().as_deref() == Some(name))
    };
    node.is("CallExpression") && !callee.flag("computed") && named("object", object) && named("property", method)
}

fn is_json_copy(node: Node) -> bool {
    let argument = node.list("arguments").into_iter().next().flatten();
    let Some(callee) = argument
        .filter(|argument| argument.is("CallExpression"))
        .and_then(|argument| argument.node("callee"))
    else {
        return false;
    };
    let name = |key: &str| {
        callee
            .node(key)
            .and_then(|part| part.name())
            .map(|name| name.into_owned())
    };
    callee.is("MemberExpression")
        && name("object").as_deref() == Some("JSON")
        && name("property").as_deref() == Some("stringify")
}

fn message(id: &str, setting: &impl Fn(&str) -> String) -> String {
    let (phrase, example) = (setting("phrase"), setting("example"));
    match id {
        "typePredicate" => format!("Do not hand-write a type guard for unknown input: parse it once at the boundary with {phrase} ({example}). A predicate over a union (`(result): result is Ok => result.kind === \"ok\"`) is fine. An exception fits only when the guard is genuinely needed."),
        "inlineNarrowing" => format!("Do not hand-narrow an `unknown` value with `typeof x === \"object\"` or `\"key\" in x`: parse it once at the boundary with {phrase} ({example}). A caught error is read with `error instanceof Error`. An exception fits only when the narrowing is genuinely needed."),
        "overloadCast" => "This overload implementation returns unknown or any, which makes its overload signatures a cast. Return a typed value, or split it into separate functions. An exception fits only when it is deliberate.".to_string(),
        "unparsedJson" => format!("Pass `JSON.parse(text)` straight into `{}(...)` inside the same `try`. An exception fits only when the text is trusted and already typed.", setting("call")),
        _ => "Copy a value with `structuredClone(value)`, not `JSON.parse(JSON.stringify(value))`. An exception fits only when it is deliberate.".to_string(),
    }
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let setting = |key: &str| context.setting(&format!("{RULE}.{key}")).unwrap_or("").to_string();
    let libraries: Vec<Library> = serde_json::from_str(&setting("libraries")).unwrap_or_default();
    let receivers = Receivers {
        scopes,
        text: context.file.text,
    };
    let mut found: Vec<(u32, u32, &str)> = Vec::new();
    for node in view.nodes() {
        let id = match node.kind() {
            "TSTypePredicate" if is_untyped_input(predicate_input_type(node)) => "typePredicate",
            "BinaryExpression" => {
                let Some(identifier) = narrowed_identifier(node).filter(|identifier| identifier.is("Identifier"))
                else {
                    continue;
                };
                let name = identifier.name().unwrap_or_default();
                if is_inside_predicate(node) || is_narrowed_by_instanceof(scopes, node, &name) {
                    continue;
                }
                let first = defs(scopes, identifier).into_iter().next();
                let declared = first.and_then(|definition| match definition.kind {
                    DefKind::Parameter => annotation_of(definition.name),
                    DefKind::Variable => definition.node.node("id").and_then(annotation_of),
                    _ => None,
                });
                if !declared.is_some_and(|kind| kind.is("TSUnknownKeyword")) {
                    continue;
                }
                "inlineNarrowing"
            }
            "FunctionDeclaration" if is_overload_cast(node) => "overloadCast",
            "CallExpression"
                if is_json_call(node, "JSON", "parse") && !receivers.is_parsed_by_schema(node, &libraries) =>
            {
                if is_json_copy(node) {
                    "jsonCopy"
                } else {
                    "unparsedJson"
                }
            }
            _ => continue,
        };
        found.push((node.start(), node.end(), id));
    }
    if setting("jsdoc") == "true" {
        let predicate = |tag: &jsdoc::Tag| {
            matches!(tag.tag.as_str(), "returns" | "return")
                && TYPE_PREDICATE.is_match(tag.kind.as_deref().unwrap_or(""))
        };
        found.extend(
            jsdoc::tagged_blocks(context.file, predicate)
                .into_iter()
                .map(|(start, end)| (start, end, "typePredicate")),
        );
    }
    let reports: Vec<(u32, u32, String)> = found
        .into_iter()
        .map(|(start, end, id)| (start, end, message(id, &setting)))
        .collect();
    for (start, end, text) in reports {
        context.report_range(RULE, start, Some(end), text);
    }
}
