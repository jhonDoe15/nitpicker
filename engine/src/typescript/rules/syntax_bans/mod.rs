//! `no-promise-chain`, `no-default-export` and `no-null`: rules that report each node an option's esquery selector
//! picks, with the option's message. The preset configures a fixed set of selectors; the plugin passes each as the
//! name of its form (`bans`) and keeps a rule with any other selector on its JS original.
use crate::typescript::rules::Context;
use crate::typescript::rules::support::view::{Node, Value};

const JSON_DATA_HOLDERS: [&str; 4] = [
    "Property",
    "ArrayExpression",
    "ConditionalExpression",
    "LogicalExpression",
];
const REACT_NULL_HOSTS: [&str; 2] = ["useRef", "createContext"];

fn path_name<'v>(node: Node<'v>, path: &[&str]) -> Option<std::borrow::Cow<'v, str>> {
    let mut current = node;
    for key in path {
        current = current.node(key)?;
    }
    current.name()
}

fn is_json_stringify(node: Node) -> bool {
    node.is("CallExpression")
        && path_name(node, &["callee", "object"]).as_deref() == Some("JSON")
        && path_name(node, &["callee", "property"]).as_deref() == Some("stringify")
}

fn is_react_null_host(node: Node) -> bool {
    node.is("CallExpression")
        && (path_name(node, &["callee"]).is_some_and(|name| REACT_NULL_HOSTS.contains(&name.as_ref()))
            || path_name(node, &["callee", "property"]).is_some_and(|name| REACT_NULL_HOSTS.contains(&name.as_ref())))
}

fn is_strict_equality(node: Node) -> bool {
    node.is("BinaryExpression") && matches!(node.text("operator").as_deref(), Some("===" | "!=="))
}

fn is_module_augmentation(node: Node) -> bool {
    node.is("TSModuleDeclaration")
        && node.get("declare") == Value::Bool(true)
        && (node.node("id").is_some_and(|id| id.is("Literal")) || node.text("kind").as_deref() == Some("global"))
}

fn allowed_null_literal(node: Node, react: bool) -> bool {
    let Some(parent) = node.parent() else { return false };
    is_strict_equality(parent)
        || is_json_stringify(parent)
        || (JSON_DATA_HOLDERS.contains(&parent.kind()) && parent.ancestors().any(is_json_stringify))
        || (react && is_react_null_host(parent))
}

fn react_null_type(node: Node) -> bool {
    node.ancestors().any(|ancestor| {
        ancestor.is("TSTypeParameterInstantiation") && ancestor.parent().is_some_and(is_react_null_host)
    })
}

fn matches(form: &str, node: Node) -> bool {
    match form {
        "promise-chain" => {
            node.is("CallExpression")
                && path_name(node, &["callee", "property"])
                    .is_some_and(|name| matches!(name.as_ref(), "then" | "catch" | "finally"))
        }
        "default-export-declaration" => {
            node.is("ExportDefaultDeclaration") && !node.ancestors().any(is_module_augmentation)
        }
        "default-export-specifier" => {
            node.is("ExportSpecifier") && path_name(node, &["exported"]).as_deref() == Some("default")
        }
        "null-literal" | "null-literal-react" => {
            node.is("Literal")
                && node.text("raw").as_deref() == Some("null")
                && !allowed_null_literal(node, form == "null-literal-react")
        }
        "null-type" => node.is("TSNullKeyword"),
        "null-type-react" => node.is("TSNullKeyword") && !react_null_type(node),
        _ => false,
    }
}

fn bans(context: &Context, rule: &str) -> Vec<(String, String)> {
    context
        .setting(&format!("{rule}.bans"))
        .and_then(|bans| serde_json::from_str(bans).ok())
        .unwrap_or_default()
}

fn check(context: &mut Context, rule: &str) {
    let Some((view, _)) = context.estree else { return };
    let bans = bans(context, rule);
    if bans.is_empty() {
        return;
    }
    let mut found = Vec::new();
    for node in std::iter::once(view.program()).chain(view.program().subtree()) {
        for (form, message) in &bans {
            if matches(form, node) {
                found.push((node.start(), node.end(), message.clone()));
            }
        }
    }
    for (start, end, message) in found {
        context.report_range(rule, start, Some(end), message);
    }
}

pub fn no_promise_chain(context: &mut Context) {
    check(context, "no-promise-chain");
}

pub fn no_default_export(context: &mut Context) {
    check(context, "no-default-export");
}

pub fn no_null(context: &mut Context) {
    check(context, "no-null");
}
