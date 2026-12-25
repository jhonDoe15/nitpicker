//! Rules of `eslint-plugin-react-x` and `eslint-plugin-react-dom` on the shared parse, reported under their plugin
//! names; the preset adds its hints when it replays them.
mod attributes;
mod dom;
mod index_key;
mod keys;
mod legacy;
mod missing_key;
mod render;

use super::support::static_value::calls::take_unsure;
use super::support::view::Node;
use super::{Context, Reported};
use crate::engine::finding::Finding;

pub const RULES: &[&str] = &[
    dom::INNER_HTML,
    dom::BUTTON_TYPE,
    dom::TARGET_BLANK,
    dom::SCRIPT_URL,
    index_key::RULE,
    keys::RULE,
    missing_key::RULE,
    render::IMMUTABILITY,
    render::PURITY,
    render::REFS,
    render::SET_STATE,
    render::STATIC_COMPONENTS,
    legacy::CLASS_COMPONENT,
    legacy::CONTEXT_PROVIDER,
    legacy::CREATE_REF,
    legacy::FORWARD_REF,
    legacy::NESTED_LAZY,
    legacy::NESTED_COMPONENTS,
    legacy::UNSTABLE_CONTEXT,
    legacy::UNSTABLE_DEFAULTS,
];

pub(crate) const TYPE_EXPRESSIONS: [&str; 5] = [
    "TSAsExpression",
    "TSTypeAssertion",
    "TSNonNullExpression",
    "TSSatisfiesExpression",
    "TSInstantiationExpression",
];

const HAND_BACK: &str = "_HandBack";

pub fn check(context: &mut Context) {
    let checks: [(&str, fn(&mut Context)); 7] = [
        (dom::INNER_HTML, dom::inner_html),
        (dom::BUTTON_TYPE, dom::button_type),
        (dom::TARGET_BLANK, dom::target_blank),
        (dom::SCRIPT_URL, dom::script_url),
        (index_key::RULE, index_key::check),
        (keys::RULE, keys::check),
        (missing_key::RULE, missing_key::check),
    ];
    for (rule, run) in checks.into_iter().chain(render::CHECKS).chain(legacy::CHECKS) {
        if context.selected.contains(&rule) {
            checked(context, rule, run);
        }
    }
}

/// Runs one rule, and hands the file back to its ESLint rule when a static value it read is one the engine cannot
/// work out but eslint-utils would.
fn checked(context: &mut Context, rule: &str, run: fn(&mut Context)) {
    take_unsure();
    let before = context.findings.len();
    run(context);
    if take_unsure() {
        context.findings.truncate(before);
        let file = context.display().to_string();
        let finding = Finding {
            file,
            line: 1,
            column: 1,
            rule: HAND_BACK.into(),
            message: rule.to_string(),
            symbol: None,
            priority: None,
            arguments: None,
            end: None,
        };
        context.findings.push(Reported::from(finding));
    }
}

/// `Extract.unwrap`: under type expressions and optional chains.
pub fn unwrap(node: Node) -> Node {
    let mut current = node;
    while TYPE_EXPRESSIONS.contains(&current.kind()) || current.is("ChainExpression") {
        match current.node("expression") {
            Some(inner) => current = inner,
            None => break,
        }
    }
    current
}

/// `Extract.getCalleeName`.
pub fn callee_name(call: Node) -> Option<String> {
    let callee = unwrap(call.node("callee")?);
    if callee.is("Identifier") {
        return callee.name().map(|name| name.into_owned());
    }
    let property = callee
        .node("property")
        .filter(|property| callee.is("MemberExpression") && !callee.flag("computed") && property.is("Identifier"))?;
    property.name().map(|name| name.into_owned())
}

/// `Extract.getFullyQualifiedName`.
pub(crate) fn qualified_name(context: &Context, node: Node) -> String {
    let expression = unwrap(node);
    let text = || context.file.slice(expression.start(), expression.end()).to_string();
    match expression.kind() {
        "Identifier" | "JSXIdentifier" | "PrivateIdentifier" => {
            expression.name().map(|name| name.into_owned()).unwrap_or_default()
        }
        "MemberExpression" if expression.flag("computed") => text(),
        "MemberExpression" | "JSXMemberExpression" => {
            let part = |key: &str| {
                expression
                    .node(key)
                    .map(|part| qualified_name(context, part))
                    .unwrap_or_default()
            };
            format!("{}.{}", part("object"), part("property"))
        }
        "JSXNamespacedName" => {
            let part = |key: &str| expression.node(key).and_then(|part| part.name()).unwrap_or_default();
            format!("{}:{}", part("namespace"), part("name"))
        }
        "JSXText" => expression
            .text("value")
            .map(|value| value.into_owned())
            .unwrap_or_default(),
        "Literal" => expression.text("raw").map(|raw| raw.into_owned()).unwrap_or_else(text),
        _ => text(),
    }
}

/// `isAPI(api)`: the node names the React API by its last segments.
pub fn is_api(context: &Context, node: Node, api: &str) -> bool {
    let name = qualified_name(context, node);
    name == api || name.ends_with(&format!(".{api}"))
}
