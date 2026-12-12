//! `react-dom/no-dangerously-set-innerhtml`, `react-dom/no-missing-button-type` and
//! `react-dom/no-unsafe-target-blank` of `eslint-plugin-react-dom`.
use super::attributes::{dom_element_type, find_attribute, static_attribute};
use crate::typescript::rules::Context;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::static_value::Js;
use crate::typescript::rules::support::view::Node;

pub const INNER_HTML: &str = "react-dom/no-dangerously-set-innerhtml";
pub const BUTTON_TYPE: &str = "react-dom/no-missing-button-type";
pub const TARGET_BLANK: &str = "react-dom/no-unsafe-target-blank";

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

fn inner_html(context: &mut Context, scopes: &Scopes, element: Node) {
    if let Some(prop) = find_attribute(scopes, element, INNER_HTML_PROP) {
        report(context, INNER_HTML, prop, "Using 'dangerouslySetInnerHTML' may have security implications.");
    }
}

fn button_type(context: &mut Context, scopes: &Scopes, element: Node) {
    if dom_element_type(scopes, element).as_deref() != Some("button") || find_attribute(scopes, element, "type").is_some() {
        return;
    }
    if let Some(opening) = element.node("openingElement") {
        report(context, BUTTON_TYPE, opening, "Missing an explicit type attribute for button.");
    }
}

fn target_blank(context: &mut Context, scopes: &Scopes, element: Node) {
    if dom_element_type(scopes, element).as_deref() != Some("a") {
        return;
    }
    if static_attribute(scopes, element, "target") != Some(Js::Str("_blank".into())) {
        return;
    }
    if !is_external_link(static_attribute(scopes, element, "href").as_ref()) {
        return;
    }
    let message = "Using 'target=\"_blank\"' on an external link without 'rel=\"noreferrer noopener\"' is a security risk.";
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

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let selected = |rule: &str| context.selected.contains(&rule);
    let inner = selected(INNER_HTML) && context.file.text.contains(INNER_HTML_PROP);
    let (button, blank) = (selected(BUTTON_TYPE), selected(TARGET_BLANK));
    if !inner && !button && !blank {
        return;
    }
    for element in view.nodes().filter(|node| node.is("JSXElement")) {
        if inner {
            inner_html(context, scopes, element);
        }
        if button {
            button_type(context, scopes, element);
        }
        if blank {
            target_blank(context, scopes, element);
        }
    }
}
