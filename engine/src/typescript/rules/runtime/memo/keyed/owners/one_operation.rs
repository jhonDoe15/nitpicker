//! Ported from `keyed/owners/one-operation.mts`: whether what a maker is given names one request or operation.
use crate::typescript::rules::runtime::lifecycles::scopes::source_of;
use crate::typescript::rules::runtime::walk::without_nested;
use crate::typescript::rules::support::nodes::{is_function, name_of};
use crate::typescript::rules::support::view::Node;
use regex::Regex;
use std::sync::LazyLock;

static OPERATION_NAME: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new("(?i)^(?:abortSignal|deadline|signal|transaction|trx|tx|(?:req|request)?(?:context|ctx)|req|request)$")
        .expect("pattern")
});
static OPERATION_TYPE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("^(?:AbortSignal|CancellationToken)").expect("pattern"));
static OPERATION_SCOPE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\bScope\.(?:Operation|REQUEST|TRANSIENT)\b").expect("pattern"));
const GIVEN_LATER: &[&str] = &["TSFunctionType", "TSMethodSignature", "TSConstructorType"];

fn pattern_of(parameter: Node) -> Node {
    let named = parameter
        .node("parameter")
        .filter(|_| parameter.is("TSParameterProperty"))
        .unwrap_or(parameter);
    named
        .node("left")
        .filter(|_| named.is("AssignmentPattern"))
        .unwrap_or(named)
}

fn names_in(pattern: Node) -> Vec<String> {
    if !pattern.is("ObjectPattern") {
        return name_of(Some(pattern)).into_iter().collect();
    }
    let properties = pattern
        .nodes("properties")
        .into_iter()
        .filter(|property| property.is("Property"));
    properties
        .filter_map(|property| name_of(property.node("key")))
        .collect()
}

fn names_operation(kind: Node) -> bool {
    let Some(name) = kind
        .node("typeName")
        .filter(|_| kind.is("TSTypeReference"))
        .and_then(|name| name_of(Some(name)))
    else {
        return false;
    };
    let picks = || {
        let keys = without_nested(kind, GIVEN_LATER)
            .into_iter()
            .filter(|node| node.is("Literal"))
            .filter_map(|node| node.text("value"));
        keys.into_iter().any(|key| OPERATION_NAME.is_match(&key))
    };
    OPERATION_TYPE.is_match(&name) || (name == "Pick" && picks())
}

fn is_typed_as_operation(pattern: Node) -> bool {
    let annotation = pattern
        .node("typeAnnotation")
        .filter(|_| matches!(pattern.kind(), "Identifier" | "ObjectPattern"));
    annotation.is_some_and(|annotation| without_nested(annotation, GIVEN_LATER).into_iter().any(names_operation))
}

pub fn is_given_one_operation(maker: Node) -> bool {
    maker.nodes("params").into_iter().map(pattern_of).any(|pattern| {
        names_in(pattern).iter().any(|name| OPERATION_NAME.is_match(name)) || is_typed_as_operation(pattern)
    })
}

fn constructor_of(body: Node) -> Option<Node> {
    let members = body
        .nodes("body")
        .into_iter()
        .filter(|member| member.is("MethodDefinition"));
    members
        .filter(|member| member.text("kind").as_deref() == Some("constructor"))
        .filter_map(|member| member.node("value"))
        .find(|made| is_function(*made))
}

pub fn is_class_for_one_operation(source: &str, body: Node) -> bool {
    let decorators = body.parent().map(|class| class.nodes("decorators")).unwrap_or_default();
    decorators
        .into_iter()
        .any(|decorator| OPERATION_SCOPE.is_match(source_of(source, decorator)))
        || constructor_of(body).is_some_and(is_given_one_operation)
}
