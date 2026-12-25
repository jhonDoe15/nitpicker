//! `isStoredText` of `rules/parsing/stored-text-sources.mts`: text read from a file, web storage, a response body or a
//! message, which a truncated write or an older value can leave unparsable.
use crate::typescript::rules::patterns::syntax::resolve_constant;
use crate::typescript::rules::security_values::defs;
use crate::typescript::rules::signatures::is_function;
use crate::typescript::rules::support::nodes::{ASSERTION_FORMS, unwrap};
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::{Node, Value};
use regex::Regex;
use std::sync::LazyLock;

const MAX_PEELS: usize = 8;
const FILE_READS: [&str; 2] = ["readFile", "readFileSync"];
const STORAGES: [&str; 2] = ["localStorage", "sessionStorage"];
const TEXT_PEELS: [&str; 3] = ["toString", "trim", "toLowerCase"];

static RESPONSES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(res|resp|response)$").expect("pattern"));
static PROJECT_FILES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        "(?i)package|pkg|manifest|tsconfig|lock|schema|template|fixture|baseline|translation|locale",
        "|i18n|openapi|import\\.meta|__dirname|__filename|json-?path|migrations|generators|executors"
    ))
    .expect("pattern")
});

fn name_of(node: Node) -> String {
    node.name().map(|name| name.into_owned()).unwrap_or_default()
}

fn callee_name(call: Node) -> String {
    let Some(callee) = call.node("callee") else {
        return String::new();
    };
    if callee.is("MemberExpression") {
        callee.node("property").map(name_of).unwrap_or_default()
    } else {
        name_of(callee)
    }
}

fn is_storage(node: Node) -> bool {
    let value = unwrap(node, ASSERTION_FORMS);
    let named = if value.is("MemberExpression") && !value.flag("computed") {
        value.node("property").map(name_of)
    } else {
        Some(name_of(value))
    };
    named.is_some_and(|name| STORAGES.contains(&name.as_str()))
}

fn is_project_file<'v>(scopes: &Scopes<'_, 'v>, text_of: &dyn Fn(Node) -> String, path: Option<Node<'v>>) -> bool {
    let Some(path) = path else { return true };
    let resolved = resolve_constant(scopes, path);
    (resolved.is("Literal") && matches!(resolved.get("value"), Value::Number(_)))
        || [path, resolved]
            .iter()
            .any(|node| PROJECT_FILES.is_match(&text_of(*node)))
}

fn is_source_call<'v>(scopes: &Scopes<'_, 'v>, text_of: &dyn Fn(Node) -> String, node: Node<'v>) -> bool {
    let name = callee_name(node);
    if FILE_READS.contains(&name.as_str()) {
        return !is_project_file(scopes, text_of, node.list("arguments").into_iter().next().flatten());
    }
    let Some(callee) = node.node("callee").filter(|callee| callee.is("MemberExpression")) else {
        return false;
    };
    let object = callee.node("object");
    if name == "getItem" {
        return object.is_some_and(is_storage);
    }
    name == "text" && object.is_some_and(|object| RESPONSES.is_match(&name_of(object)))
}

fn is_message_handler(node: Node) -> bool {
    if !is_function(node) {
        return false;
    }
    let Some(call) = node.parent().filter(|call| call.is("CallExpression")) else {
        return false;
    };
    let event = call.list("arguments").into_iter().next().flatten();
    ["on", "once", "addEventListener"].contains(&callee_name(call).as_str())
        && event.is_some_and(|event| {
            event.is("Literal")
                && matches!(event.get("value"), Value::Text(..))
                && event.text("value").as_deref() == Some("message")
        })
}

fn is_message_parameter<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> bool {
    if !node.is("Identifier") {
        return false;
    }
    let found = defs(scopes, node);
    let [definition] = found.as_slice() else { return false };
    if definition.kind != DefKind::Parameter {
        return false;
    }
    let owner = definition.node;
    is_function(owner)
        && owner.list("params").into_iter().next().flatten() == Some(definition.name)
        && is_message_handler(owner)
}

fn peel_once(node: Node) -> Option<Node> {
    if node.is("AwaitExpression") {
        return node.node("argument");
    }
    if node.is("ChainExpression") || node.is("TSNonNullExpression") || node.is("TSAsExpression") {
        return node.node("expression");
    }
    if node.is("LogicalExpression") && node.text("operator").as_deref() != Some("&&") {
        return node.node("left");
    }
    if !node.is("CallExpression") {
        return None;
    }
    let callee = node.node("callee")?;
    let first = node.list("arguments").into_iter().next().flatten();
    if callee.is("MemberExpression")
        && callee
            .node("property")
            .is_some_and(|property| TEXT_PEELS.contains(&name_of(property).as_str()))
    {
        return callee.node("object");
    }
    if name_of(callee) == "String" { first } else { None }
}

fn peeled<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> Node<'v> {
    let mut steps = vec![resolve_constant(scopes, unwrap(node, ASSERTION_FORMS))];
    let mut index = 0;
    while index < steps.len() {
        let next = if steps.len() > MAX_PEELS {
            None
        } else {
            peel_once(steps[index])
        };
        let Some(next) = next else { break };
        steps.push(resolve_constant(scopes, next));
        index += 1;
    }
    steps[steps.len() - 1]
}

pub fn is_stored_text<'v>(scopes: &Scopes<'_, 'v>, text_of: &dyn Fn(Node) -> String, argument: Node<'v>) -> bool {
    let source = peeled(scopes, argument);
    if source.is("CallExpression") {
        return is_source_call(scopes, text_of, source);
    }
    if source.is("MemberExpression")
        && source
            .node("property")
            .is_some_and(|property| name_of(property) == "data")
    {
        return source
            .node("object")
            .is_some_and(|object| is_message_parameter(scopes, object));
    }
    is_message_parameter(scopes, source)
}
