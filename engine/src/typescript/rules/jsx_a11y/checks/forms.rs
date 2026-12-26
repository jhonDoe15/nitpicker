//! The rules on form controls: `autocomplete-valid` (the axe-core check it runs, written from its behaviour),
//! `label-has-associated-control` and `control-has-associated-label`, with the preset's options.
use super::Tag;
use crate::typescript::rules::jsx_a11y::props::value::{Unsure, V};
use crate::typescript::rules::jsx_a11y::props::{get_prop, has_prop, literal_prop_value, prop_value};
use crate::typescript::rules::jsx_a11y::traits::elements::is_interactive_element;
use crate::typescript::rules::jsx_a11y::traits::labels::{js_trim, matches_pattern, may_contain, may_have_label};
use crate::typescript::rules::jsx_a11y::traits::roles::is_interactive_role;
use crate::typescript::rules::jsx_a11y::traits::state::is_hidden;
use crate::typescript::rules::jsx_a11y::{Checked, Run};
use crate::typescript::rules::support::view::Node;
use crate::typescript::strings::is_space;

const INPUT_TYPES: [&str; 22] = [
    "hidden",
    "text",
    "search",
    "tel",
    "url",
    "email",
    "password",
    "date",
    "month",
    "week",
    "time",
    "datetime-local",
    "number",
    "range",
    "color",
    "checkbox",
    "radio",
    "file",
    "submit",
    "image",
    "reset",
    "button",
];
const STATE_TERMS: [&str; 11] = [
    "none",
    "false",
    "true",
    "disabled",
    "enabled",
    "undefined",
    "null",
    "xoff",
    "xon",
    "on",
    "off",
];
const IGNORED: [&str; 5] = ["text", "pronouns", "gender", "message", "content"];
const LOCATIONS: [&str; 2] = ["billing", "shipping"];
const QUALIFIERS: [&str; 5] = ["home", "work", "mobile", "fax", "pager"];
const STANDALONE: [&str; 44] = [
    "name",
    "honorific-prefix",
    "given-name",
    "additional-name",
    "family-name",
    "honorific-suffix",
    "nickname",
    "username",
    "new-password",
    "current-password",
    "organization-title",
    "organization",
    "street-address",
    "address-line1",
    "address-line2",
    "address-line3",
    "address-level4",
    "address-level3",
    "address-level2",
    "address-level1",
    "country",
    "country-name",
    "postal-code",
    "cc-name",
    "cc-given-name",
    "cc-additional-name",
    "cc-family-name",
    "cc-number",
    "cc-exp",
    "cc-exp-month",
    "cc-exp-year",
    "cc-csc",
    "cc-type",
    "transaction-currency",
    "transaction-amount",
    "language",
    "bday",
    "bday-day",
    "bday-month",
    "bday-year",
    "sex",
    "url",
    "photo",
    "one-time-code",
];
const QUALIFIED: [&str; 10] = [
    "tel",
    "tel-country-code",
    "tel-national",
    "tel-area-code",
    "tel-local",
    "tel-local-prefix",
    "tel-local-suffix",
    "tel-extension",
    "email",
    "impp",
];

/// The controls `label-has-associated-control` looks for, with the preset's `[A-Z]*`.
const CONTROLS: [&str; 7] = ["input", "meter", "output", "progress", "select", "textarea", "[A-Z]*"];
const IGNORED_ELEMENTS: [&str; 10] = [
    "audio", "canvas", "embed", "input", "select", "td", "textarea", "tr", "video", "link",
];
const IGNORED_ROLES: [&str; 10] = [
    "grid",
    "listbox",
    "menu",
    "menubar",
    "radiogroup",
    "row",
    "tablist",
    "toolbar",
    "tree",
    "treegrid",
];

pub fn opening(run: &mut Run, tag: &Tag) {
    run.attempt("jsx-a11y/autocomplete-valid", |run| autocomplete(run, tag));
}

pub fn element(run: &mut Run, node: Node, tag: &Tag) {
    run.attempt("jsx-a11y/label-has-associated-control", |run| {
        label_control(run, node, tag)
    });
    run.attempt("jsx-a11y/control-has-associated-label", |run| {
        control_label(run, node, tag)
    });
}

/// The input type axe-core gives a virtual `input`: a type it does not know is `text`.
fn input_type(value: V) -> Result<String, Unsure> {
    let lower = match value {
        V::Str(text) => text.to_lowercase(),
        value if !value.truthy() => String::new(),
        _ => return Err(Unsure),
    };
    Ok(if INPUT_TYPES.contains(&lower.as_str()) {
        lower
    } else {
        "text".into()
    })
}

/// `isValidAutocomplete` with the check's options: `None` for a value axe-core leaves incomplete.
fn valid_autocomplete(value: &str) -> Option<bool> {
    let lower = value.to_lowercase();
    let value = js_trim(&lower);
    if value.is_empty() || STATE_TERMS.contains(&value) {
        return Some(true);
    }
    let mut terms: Vec<&str> = value.split(is_space).filter(|term| !term.is_empty()).collect();
    if terms.last() == Some(&"webauthn") {
        terms.pop();
        if terms.is_empty() {
            return Some(false);
        }
    }
    let mut standalone = true;
    if terms
        .first()
        .is_some_and(|first| first.len() > 8 && first.starts_with("section-"))
    {
        terms.remove(0);
    }
    if terms.first().is_some_and(|first| LOCATIONS.contains(first)) {
        terms.remove(0);
    }
    if terms.first().is_some_and(|first| QUALIFIERS.contains(first)) {
        terms.remove(0);
        standalone = false;
    }
    let [purpose] = terms.as_slice() else {
        return Some(false);
    };
    if IGNORED.contains(purpose) {
        return None;
    }
    Some((standalone && STANDALONE.contains(purpose)) || QUALIFIED.contains(purpose))
}

fn autocomplete(run: &mut Run, tag: &Tag) -> Checked {
    let kind = tag.kind()?;
    let V::Str(value) = literal_prop_value(get_prop(&tag.attributes, "autocomplete")?)? else {
        return Ok(());
    };
    if kind != "input" {
        return Ok(());
    }
    let kind = match literal_prop_value(get_prop(&tag.attributes, "type")?)? {
        V::Null => V::Undefined,
        other => other,
    };
    let kind = input_type(kind)?;
    if js_trim(&value).is_empty() || ["submit", "reset", "button", "hidden"].contains(&kind.as_str()) {
        return Ok(());
    }
    if valid_autocomplete(&value) == Some(false) {
        run.report(
            "jsx-a11y/autocomplete-valid",
            tag.node,
            "the autocomplete attribute is incorrectly formatted".into(),
        );
    }
    Ok(())
}

/// `validateHtmlFor` with the default `htmlFor` attribute.
fn has_html_for(tag: &Tag) -> Result<bool, Unsure> {
    if !has_prop(&tag.attributes, "htmlFor")? {
        return Ok(false);
    }
    Ok(prop_value(get_prop(&tag.attributes, "htmlFor")?)?.truthy())
}

fn label_control(run: &mut Run, node: Node, tag: &Tag) -> Checked {
    if !matches_pattern(tag.kind()?, "label") {
        return Ok(());
    }
    let html_for = has_html_for(tag)?;
    let mut nested = false;
    for control in CONTROLS {
        if may_contain(node, control, 1, 2)? {
            nested = true;
            break;
        }
    }
    let message = if !may_have_label(node, 0, 2, &CONTROLS)? {
        "A form label must have accessible text."
    } else if !html_for && !nested {
        "A form label must either have a valid htmlFor attribute or a control as a descendant."
    } else {
        return Ok(());
    };
    run.report("jsx-a11y/label-has-associated-control", tag.node, message.into());
    Ok(())
}

fn control_label(run: &mut Run, node: Node, tag: &Tag) -> Checked {
    let kind = tag.kind()?;
    let attributes = &tag.attributes;
    let role = literal_prop_value(get_prop(attributes, "role")?)?;
    if IGNORED_ELEMENTS.contains(&kind) || IGNORED_ROLES.iter().any(|ignored| role == V::text(*ignored)) {
        return Ok(());
    }
    let dom = tag.is_dom()?;
    let hidden = is_hidden(kind, attributes)?;
    let interactive_element = is_interactive_element(kind, attributes)?;
    let interactive_role = is_interactive_role(attributes)?;
    if hidden || !(interactive_element || (dom && interactive_role)) {
        return Ok(());
    }
    if !may_have_label(node, 0, 2, &[])? {
        run.report(
            "jsx-a11y/control-has-associated-label",
            tag.node,
            "A control must be associated with a text label.".into(),
        );
    }
    Ok(())
}
