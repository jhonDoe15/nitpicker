//! `react-dom/no-dangerously-set-innerhtml`, `react-dom/no-missing-button-type`, `react-dom/no-script-url` and
//! `react-dom/no-unsafe-target-blank` of `eslint-plugin-react-dom`.
use super::attributes::{dom_element_type, find_attribute, resolve, static_attribute};
use super::unwrap;
use crate::typescript::rules::Context;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::static_value::calls::{mark_unsure, take_unsure};
use crate::typescript::rules::support::static_value::{Js, static_value};
use crate::typescript::rules::support::view::Node;

pub const INNER_HTML: &str = "react-dom/no-dangerously-set-innerhtml";
pub const BUTTON_TYPE: &str = "react-dom/no-missing-button-type";
pub const TARGET_BLANK: &str = "react-dom/no-unsafe-target-blank";
pub const SCRIPT_URL: &str = "react-dom/no-script-url";

const INNER_HTML_PROP: &str = "dangerouslySetInnerHTML";

fn report(context: &mut Context, rule: &str, node: Node, message: &str) {
    context.report_range(rule, node.start(), Some(node.end()), message.to_string());
}

fn is_word(unit: u8) -> bool {
    unit.is_ascii_alphanumeric() || unit == b'_'
}

/// `isExternalLinkLike`: `https://`, a scheme or `//`.
fn is_external_link(value: Option<&Js>) -> bool {
    let Some(Js::Str(text)) = value else { return false };
    if text.starts_with("https://") || text.starts_with("//") {
        return true;
    }
    let bytes = text.as_bytes();
    let word = bytes.iter().take_while(|unit| is_word(**unit)).count();
    word > 0 && bytes.get(word) == Some(&b':')
}

/// `isSafeRel`: `noreferrer` as a whole word.
fn is_safe_rel(value: Option<&Js>) -> bool {
    let Some(Js::Str(text)) = value else { return false };
    let bytes = text.as_bytes();
    text.match_indices("noreferrer").any(|(at, found)| {
        let before = at == 0 || !is_word(bytes[at - 1]);
        let after = bytes.get(at + found.len()).is_none_or(|unit| !is_word(*unit));
        before && after
    })
}

fn elements<'v>(context: &Context<'_, 'v>) -> Vec<Node<'v>> {
    context
        .estree
        .map(|(view, _)| view.nodes().filter(|node| node.is("JSXElement")).collect())
        .unwrap_or_default()
}

pub fn inner_html(context: &mut Context) {
    let Some((_, scopes)) = context.estree else { return };
    if !context.file.text.contains(INNER_HTML_PROP) {
        return;
    }
    for element in elements(context) {
        if let Some(prop) = find_attribute(scopes, element, INNER_HTML_PROP) {
            report(
                context,
                INNER_HTML,
                prop,
                "Using 'dangerouslySetInnerHTML' may have security implications.",
            );
        }
    }
}

pub fn button_type(context: &mut Context) {
    let Some((_, scopes)) = context.estree else { return };
    for element in elements(context) {
        if dom_element_type(scopes, element).as_deref() != Some("button")
            || find_attribute(scopes, element, "type").is_some()
        {
            continue;
        }
        if let Some(opening) = element.node("openingElement") {
            report(
                context,
                BUTTON_TYPE,
                opening,
                "Missing an explicit type attribute for button.",
            );
        }
    }
}

pub fn target_blank(context: &mut Context) {
    let Some((_, scopes)) = context.estree else { return };
    for element in elements(context) {
        unsafe_target(context, scopes, element);
    }
}

fn unsafe_target(context: &mut Context, scopes: &Scopes, element: Node) {
    if dom_element_type(scopes, element).as_deref() != Some("a") {
        return;
    }
    if static_attribute(scopes, element, "target") != Some(Js::Str("_blank".into())) {
        return;
    }
    if !is_external_link(static_attribute(scopes, element, "href").as_ref()) {
        return;
    }
    let message =
        "Using 'target=\"_blank\"' on an external link without 'rel=\"noreferrer noopener\"' is a security risk.";
    let Some(rel) = find_attribute(scopes, element, "rel") else {
        if let Some(opening) = element.node("openingElement") {
            report(context, TARGET_BLANK, opening, message);
        }
        return;
    };
    if !is_safe_rel(static_attribute(scopes, element, "rel").as_ref()) {
        report(context, TARGET_BLANK, rel, message);
    }
}

/// `RE_JAVASCRIPT_PROTOCOL`: `javascript:` after leading control characters and spaces, with tabs and line breaks
/// allowed between the letters, case folded as a `u` and `i` regular expression folds it.
fn is_javascript_url(text: &str) -> bool {
    let mut chars = text
        .chars()
        .skip_while(|unit| *unit <= '\u{1f}' || *unit == ' ')
        .peekable();
    for wanted in "javascript".chars() {
        let Some(found) = chars.next() else { return false };
        if !(found.eq_ignore_ascii_case(&wanted) || wanted == 's' && found == '\u{17f}') {
            return false;
        }
        while chars.next_if(|unit| matches!(unit, '\t' | '\n' | '\r')).is_some() {}
    }
    chars.next() == Some(':')
}

/// `resolveAttributeValue(context, attribute).toStatic()` of a `JSXAttribute`.
fn attribute_value(scopes: &Scopes, value: Node) -> Option<Js> {
    match value.kind() {
        "Literal" => value.text("value").map(|text| Js::Str(text.into_owned())),
        "JSXExpressionContainer" => value
            .node("expression")
            .filter(|expression| !expression.is("JSXEmptyExpression"))
            .and_then(|expression| static_value(scopes, expression)),
        _ => None,
    }
}

/// An expression whose value is an object whatever eslint-utils makes of it, so a value the engine is unsure of
/// cannot be a `javascript:` string: an object, array, `new`, function, class or element, directly or as the
/// initializer of the name it reads.
fn never_string(scopes: &Scopes, node: Option<Node>, depth: usize) -> bool {
    let Some(node) = node.map(unwrap) else { return false };
    match node.kind() {
        "ObjectExpression"
        | "ArrayExpression"
        | "NewExpression"
        | "ArrowFunctionExpression"
        | "FunctionExpression"
        | "ClassExpression"
        | "JSXElement"
        | "JSXFragment" => true,
        "Identifier" if depth < 8 => never_string(scopes, resolve(scopes, node), depth + 1),
        _ => false,
    }
}

pub fn script_url(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let mut unsure = take_unsure();
    for attribute in view.nodes().filter(|node| node.is("JSXAttribute")) {
        let named = attribute.node("name").is_some_and(|name| name.is("JSXIdentifier"));
        let Some(value) = attribute.node("value").filter(|_| named) else {
            continue;
        };
        let found = attribute_value(scopes, value);
        if take_unsure() && !never_string(scopes, value.node("expression"), 0) {
            unsure = true;
        }
        if let Some(Js::Str(text)) = found
            && is_javascript_url(&text)
        {
            report(
                context,
                SCRIPT_URL,
                value,
                "Using a `javascript:` URL is a security risk and should be avoided.",
            );
        }
    }
    if unsure {
        mark_unsure();
    }
}
