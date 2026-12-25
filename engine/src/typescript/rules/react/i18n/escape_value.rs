//! `react-i18next-escape-value`: interpolation values that i18next and React both escape.
use crate::typescript::rules::Context;
use crate::typescript::rules::react::effects::declared_variables;
use crate::typescript::rules::react::jsx::attribute_named;
use crate::typescript::rules::react::names::unwrapped;
use crate::typescript::rules::react::{defs_of, name_of, references_of, string_of};
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use regex::Regex;
use std::sync::LazyLock;

const RULE: &str = "react-i18next-escape-value";
/// The caller keeps a finding when the project uses react-i18next and does not turn the escaping off.
const ESCAPES: &str = "i18next-escapes";
const MESSAGE: &str = "i18next escapes interpolation values and React escapes the rendered text again, so `&`, `<` and \
    quotes in a value show as `&amp;` and `&#39;`. Set `interpolation: { escapeValue: false }` once where i18next is \
    initialised (react-i18next escapes through React) or in this call; keep escaping for `dangerouslySetInnerHTML`.";
const RESERVED: [&str; 19] = [
    "count",
    "context",
    "defaultValue",
    "ns",
    "lng",
    "lngs",
    "fallbackLng",
    "replace",
    "interpolation",
    "returnObjects",
    "returnDetails",
    "joinArrays",
    "postProcess",
    "keySeparator",
    "nsSeparator",
    "skipInterpolation",
    "ordinal",
    "defaultValue_one",
    "defaultValue_other",
];
const SAFE_METHODS: [&str; 6] = [
    "toLocaleString",
    "toLocaleDateString",
    "toLocaleTimeString",
    "toFixed",
    "toPrecision",
    "toISOString",
];
const ARITHMETIC: [&str; 5] = ["-", "*", "/", "%", "**"];
const WRAPPERS: [&str; 4] = [
    "ChainExpression",
    "ConditionalExpression",
    "LogicalExpression",
    "TemplateLiteral",
];

static FORMATTER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)format|intl|number|date|time|currency").expect("pattern"));

fn import_source(scopes: &Scopes, identifier: Node) -> Option<String> {
    let definitions = defs_of(scopes, identifier)?;
    let first = definitions.first()?;
    let declaration = first.node.parent().filter(|parent| parent.is("ImportDeclaration"))?;
    if first.kind != DefKind::ImportBinding {
        return None;
    }
    declaration.node("source").and_then(string_of)
}

fn is_from_translation_hook(scopes: &Scopes, identifier: Node, key: &str) -> bool {
    let Some(definitions) = defs_of(scopes, identifier) else {
        return false;
    };
    let Some(first) = definitions.first().filter(|first| first.kind == DefKind::Variable) else {
        return false;
    };
    let hook = first
        .node
        .node("init")
        .filter(|init| init.is("CallExpression"))
        .and_then(|init| name_of(init.node("callee")));
    if hook.as_deref() != Some("useTranslation") {
        return false;
    }
    let Some(id) = first.node.node("id") else { return false };
    if id.is("ArrayPattern") {
        return key == "t" && id.list("elements").first().copied().flatten() == Some(first.name);
    }
    id.is("ObjectPattern")
        && id.nodes("properties").into_iter().any(|property| {
            property.is("Property")
                && name_of(property.node("key")).as_deref() == Some(key)
                && property.node("value") == Some(first.name)
        })
}

fn is_translate_function(scopes: &Scopes, callee: Node) -> bool {
    if callee.is("MemberExpression") {
        let Some(object) = callee.node("object").filter(|object| object.is("Identifier")) else {
            return false;
        };
        return !callee.flag("computed")
            && name_of(callee.node("property")).as_deref() == Some("t")
            && (import_source(scopes, object).as_deref() == Some("i18next")
                || is_from_translation_hook(scopes, object, "i18n"));
    }
    callee.is("Identifier")
        && (import_source(scopes, callee).as_deref() == Some("i18next")
            || is_from_translation_hook(scopes, callee, "t"))
}

fn is_formatted_call(call: Node) -> bool {
    let Some(callee) = call.node("callee").map(unwrapped) else {
        return false;
    };
    if callee.is("Identifier") {
        return name_of(Some(callee)).is_some_and(|name| name == "Number" || FORMATTER.is_match(&name));
    }
    if !callee.is("MemberExpression") || callee.flag("computed") {
        return false;
    }
    let method = name_of(callee.node("property")).unwrap_or_default();
    SAFE_METHODS.contains(&method.as_str())
        || callee
            .node("object")
            .filter(|object| object.is("Identifier"))
            .and_then(|object| name_of(Some(object)))
            .is_some_and(|object| object == "Math" || (method == "format" && FORMATTER.is_match(&object)))
}

fn is_plain_value(value: Node) -> bool {
    let node = unwrapped(value);
    match node.kind() {
        "Literal" => true,
        "TemplateLiteral" => node.list("expressions").is_empty(),
        "BinaryExpression" => node
            .text("operator")
            .is_some_and(|operator| ARITHMETIC.contains(&&*operator)),
        "CallExpression" => is_formatted_call(node),
        _ => false,
    }
}

fn interpolates_values(options: Node) -> bool {
    let keys: Vec<Node> = options
        .nodes("properties")
        .into_iter()
        .filter(|property| property.is("Property"))
        .collect();
    let key_name = |property: Node| name_of(property.node("key"));
    !keys
        .iter()
        .any(|property| key_name(*property).as_deref() == Some("interpolation"))
        && keys.iter().any(|property| {
            !(property.flag("computed")
                || RESERVED.contains(&key_name(*property).unwrap_or_default().as_str())
                || property.node("value").is_some_and(is_plain_value))
        })
}

fn options_of(call: Node) -> Option<Node> {
    call.list("arguments")
        .into_iter()
        .skip(1)
        .flatten()
        .filter(|argument| argument.is("ObjectExpression"))
        .last()
}

fn rendered_by_jsx(node: Node) -> bool {
    let Some(container) = node.ancestors().find(|ancestor| !WRAPPERS.contains(&ancestor.kind())) else {
        return false;
    };
    if !container.is("JSXExpressionContainer") {
        return false;
    }
    let Some(owner) = container.parent() else { return false };
    owner.is("JSXElement")
        || owner.is("JSXFragment")
        || (owner.is("JSXAttribute") && name_of(owner.node("name")).as_deref() != Some("dangerouslySetInnerHTML"))
}

fn result_rendered(scopes: &Scopes, call: Node) -> bool {
    let Some(parent) = call.parent() else { return false };
    let declarator = if parent.is("ChainExpression") {
        parent.parent()
    } else {
        Some(parent)
    };
    if let Some(declarator) = declarator.filter(|declarator| {
        declarator.is("VariableDeclarator") && declarator.node("id").is_some_and(|id| id.is("Identifier"))
    }) {
        let Some(variable) = declared_variables(scopes, declarator).first().copied() else {
            return false;
        };
        return references_of(scopes, variable)
            .iter()
            .any(|reference| rendered_by_jsx(reference.identifier));
    }
    rendered_by_jsx(call)
}

fn trans_values(opening: Node) -> Option<Node> {
    let value = attribute_named(opening, "values")?.node("value")?;
    value
        .node("expression")
        .filter(|expression| value.is("JSXExpressionContainer") && expression.is("ObjectExpression"))
}

fn report(context: &mut Context, node: Node) {
    context.report_when(
        RULE,
        node.start(),
        Some(node.end()),
        MESSAGE.to_string(),
        vec![(ESCAPES.into(), String::new())],
    );
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let mut found = Vec::new();
    for node in view.nodes() {
        if node.is("CallExpression") {
            let flagged = options_of(node).is_some_and(interpolates_values)
                && node
                    .node("callee")
                    .is_some_and(|callee| is_translate_function(scopes, callee))
                && result_rendered(scopes, node);
            if flagged {
                found.push(node);
            }
        } else if node.is("JSXOpeningElement") {
            let name = node
                .node("name")
                .filter(|name| name.is("JSXIdentifier") && name.name().as_deref() == Some("Trans"));
            let is_trans = name.is_some_and(|name| import_source(scopes, name).as_deref() == Some("react-i18next"))
                && attribute_named(node, "shouldUnescape").is_none()
                && attribute_named(node, "tOptions").is_none();
            if is_trans && trans_values(node).is_some_and(interpolates_values) {
                found.push(node);
            }
        }
    }
    for node in found {
        report(context, node);
    }
}
