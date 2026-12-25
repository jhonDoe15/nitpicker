//! The rules on handlers and roles that make an element interactive: `no-interactive-element-to-noninteractive-role`,
//! `no-noninteractive-element-to-interactive-role`, `click-events-have-key-events`, `mouse-events-have-key-events`,
//! `no-noninteractive-element-interactions` and `no-static-element-interactions`, with the preset's options.
use super::Tag;
use crate::typescript::rules::jsx_a11y::data::tables;
use crate::typescript::rules::jsx_a11y::props::extract::text_of;
use crate::typescript::rules::jsx_a11y::props::inert::is_inert_handler;
use crate::typescript::rules::jsx_a11y::props::value::{Unsure, V};
use crate::typescript::rules::jsx_a11y::props::{
    get_prop, has_any_prop, has_prop, literal_prop_value, prop_name, prop_value,
};
use crate::typescript::rules::jsx_a11y::traits::elements::{is_interactive_element, is_non_interactive_element};
use crate::typescript::rules::jsx_a11y::traits::roles::{
    explicit_role, is_abstract_role, is_interactive_role, is_non_interactive_role, is_presentation_role,
};
use crate::typescript::rules::jsx_a11y::traits::state::{is_content_editable, is_hidden, is_non_literal};
use crate::typescript::rules::jsx_a11y::{Checked, Run};
use crate::typescript::rules::support::view::Node;

const LIST_ROLES: &[&str] = &[
    "listbox",
    "menu",
    "menubar",
    "radiogroup",
    "tablist",
    "tree",
    "treegrid",
];

/// The roles the preset allows on each element for `no-noninteractive-element-to-interactive-role`.
fn allowed_interactive(kind: &str) -> &'static [&'static str] {
    match kind {
        "ul" | "ol" => LIST_ROLES,
        "li" => &[
            "menuitem",
            "menuitemradio",
            "menuitemcheckbox",
            "option",
            "row",
            "tab",
            "treeitem",
        ],
        "table" => &["grid"],
        "td" => &["gridcell"],
        "fieldset" => &["radiogroup", "presentation"],
        _ => &[],
    }
}

/// The handlers the preset gives `no-noninteractive-element-interactions`.
const NON_INTERACTIVE_HANDLERS: [&str; 8] = [
    "onClick",
    "onError",
    "onLoad",
    "onMouseDown",
    "onMouseUp",
    "onKeyPress",
    "onKeyDown",
    "onKeyUp",
];

/// The handlers the preset lets each element have in `no-noninteractive-element-interactions`; the option object
/// also has the key `handlers`, which the rule reads as an element type too.
fn allowed_handlers(kind: &str) -> Option<&'static [&'static str]> {
    match kind {
        "alert" | "dialog" => Some(&["onKeyUp", "onKeyDown", "onKeyPress"]),
        "body" | "iframe" | "img" => Some(&["onError", "onLoad"]),
        "handlers" => Some(&NON_INTERACTIVE_HANDLERS),
        _ => None,
    }
}

const STATIC_HANDLERS: [&str; 6] = [
    "onClick",
    "onMouseDown",
    "onMouseUp",
    "onKeyPress",
    "onKeyDown",
    "onKeyUp",
];

pub fn attribute(run: &mut Run, node: Node, tag: &Tag) {
    run.attempt("jsx-a11y/no-interactive-element-to-noninteractive-role", |run| {
        to_non_interactive(run, node, tag)
    });
    run.attempt("jsx-a11y/no-noninteractive-element-to-interactive-role", |run| {
        to_interactive(run, node, tag)
    });
}

pub fn opening(run: &mut Run, tag: &Tag) {
    run.attempt("jsx-a11y/click-events-have-key-events", |run| click_keys(run, tag));
    run.attempt("jsx-a11y/mouse-events-have-key-events", |run| mouse_keys(run, tag));
    run.attempt("jsx-a11y/no-noninteractive-element-interactions", |run| {
        non_interactive_handlers(run, tag)
    });
    run.attempt("jsx-a11y/no-static-element-interactions", |run| {
        static_handlers(run, tag)
    });
}

fn to_non_interactive(run: &mut Run, node: Node, tag: &Tag) -> Checked {
    if prop_name(node)? != "role" {
        return Ok(());
    }
    let kind = tag.kind()?;
    let role = literal_prop_value(get_prop(&tag.attributes, "role")?)?;
    if !tag.is_dom()? {
        return Ok(());
    }
    let allowed: &[&str] = match kind {
        "tr" => &["none", "presentation"],
        "canvas" => &["img"],
        _ => &[],
    };
    if allowed.iter().any(|name| role == V::text(*name)) {
        return Ok(());
    }
    let attributes = &tag.attributes;
    if is_interactive_element(kind, attributes)?
        && (is_non_interactive_role(kind, attributes)? || is_presentation_role(attributes)?)
    {
        run.report(
            "jsx-a11y/no-interactive-element-to-noninteractive-role",
            node,
            "Interactive elements should not be assigned non-interactive roles.".into(),
        );
    }
    Ok(())
}

fn to_interactive(run: &mut Run, node: Node, tag: &Tag) -> Checked {
    if prop_name(node)? != "role" {
        return Ok(());
    }
    let kind = tag.kind()?;
    let role = explicit_role(&tag.attributes)?;
    if !tag.is_dom()? || role.is_some_and(|role| allowed_interactive(kind).contains(&role.as_str())) {
        return Ok(());
    }
    if is_non_interactive_element(kind, &tag.attributes)? && is_interactive_role(&tag.attributes)? {
        run.report(
            "jsx-a11y/no-noninteractive-element-to-interactive-role",
            node,
            "Non-interactive elements should not be assigned interactive roles.".into(),
        );
    }
    Ok(())
}

fn click_keys(run: &mut Run, tag: &Tag) -> Checked {
    let attributes = &tag.attributes;
    if get_prop(attributes, "onclick")?.is_none() {
        return Ok(());
    }
    let kind = tag.kind()?;
    if !tag.is_dom()?
        || is_hidden(kind, attributes)?
        || is_presentation_role(attributes)?
        || is_interactive_element(kind, attributes)?
    {
        return Ok(());
    }
    if is_inert_handler(run.scopes(), get_prop(attributes, "onClick")?) {
        return Ok(());
    }
    if !has_any_prop(attributes, &["onkeydown", "onkeyup", "onkeypress"])? {
        let message = "Visible, non-interactive elements with click handlers must have at least one keyboard listener.";
        run.report("jsx-a11y/click-events-have-key-events", tag.node, message.into());
    }
    Ok(())
}

fn first_with_value(attributes: &[Node], handlers: &[&'static str]) -> Result<Option<&'static str>, Unsure> {
    for handler in handlers {
        if !prop_value(get_prop(attributes, handler)?)?.is_nullish() {
            return Ok(Some(handler));
        }
    }
    Ok(None)
}

fn mouse_keys(run: &mut Run, tag: &Tag) -> Checked {
    let Some(name) = tag.node.node("name").filter(|name| name.is("JSXIdentifier")) else {
        return Ok(());
    };
    if !tables().dom.contains_key(&text_of(name, "name")?) {
        return Ok(());
    }
    let attributes = &tag.attributes;
    let pairs = [
        (["onMouseOver", "onMouseEnter"], "onFocus"),
        (["onMouseOut", "onMouseLeave"], "onBlur"),
    ];
    for (handlers, companion) in pairs {
        let Some(handler) = first_with_value(attributes, &handlers)? else {
            continue;
        };
        if prop_value(get_prop(attributes, companion)?)?.is_nullish() {
            let reported = get_prop(attributes, handler)?.ok_or(Unsure)?.node();
            let message = format!("{handler} must be accompanied by {companion} for accessibility.");
            run.report("jsx-a11y/mouse-events-have-key-events", reported, message);
        }
    }
    Ok(())
}

/// Whether every handler of the list the element has only stops the event or moves focus through a ref.
fn all_inert(run: &Run, attributes: &[Node], handlers: &[&str]) -> Result<bool, Unsure> {
    for handler in handlers {
        let prop = get_prop(attributes, handler)?;
        if prop.is_some() && !is_inert_handler(run.scopes(), prop) {
            return Ok(false);
        }
    }
    Ok(true)
}

fn has_handler(attributes: &[Node], handlers: &[&str]) -> Result<bool, Unsure> {
    for handler in handlers {
        if has_prop(attributes, handler)? && !prop_value(get_prop(attributes, handler)?)?.is_nullish() {
            return Ok(true);
        }
    }
    Ok(false)
}

fn non_interactive_handlers(run: &mut Run, tag: &Tag) -> Checked {
    let kind = tag.kind()?;
    let mut attributes = tag.attributes.clone();
    if let Some(allowed) = allowed_handlers(kind) {
        let mut kept = Vec::new();
        for attribute in attributes
            .into_iter()
            .filter(|attribute| !attribute.is("JSXSpreadAttribute"))
        {
            if !allowed.contains(&prop_name(attribute)?.as_str()) {
                kept.push(attribute);
            }
        }
        attributes = kept;
    }
    let attributes = &attributes;
    let handled = has_handler(attributes, &NON_INTERACTIVE_HANDLERS)?;
    if !tag.is_dom()?
        || !handled
        || is_content_editable(attributes)?
        || is_hidden(kind, attributes)?
        || is_presentation_role(attributes)?
    {
        return Ok(());
    }
    if is_interactive_element(kind, attributes)?
        || is_interactive_role(attributes)?
        || (!is_non_interactive_element(kind, attributes)? && !is_non_interactive_role(kind, attributes)?)
        || is_abstract_role(kind, attributes)?
    {
        return Ok(());
    }
    let message = "Non-interactive elements should not be assigned mouse or keyboard event listeners.";
    run.report(
        "jsx-a11y/no-noninteractive-element-interactions",
        tag.node,
        message.into(),
    );
    Ok(())
}

fn static_handlers(run: &mut Run, tag: &Tag) -> Checked {
    let kind = tag.kind()?;
    let attributes = &tag.attributes;
    let handled = has_handler(attributes, &STATIC_HANDLERS)?;
    if !tag.is_dom()? || !handled || is_hidden(kind, attributes)? || is_presentation_role(attributes)? {
        return Ok(());
    }
    if is_interactive_element(kind, attributes)?
        || is_interactive_role(attributes)?
        || is_non_interactive_element(kind, attributes)?
        || is_non_interactive_role(kind, attributes)?
        || is_abstract_role(kind, attributes)?
        || is_non_literal(attributes, "role")?
        || all_inert(run, attributes, &STATIC_HANDLERS)?
    {
        return Ok(());
    }
    let message = "Avoid non-native interactive elements. If using native HTML is not possible, add an appropriate role and \
                   support for tabbing, mouse, keyboard, and touch inputs to an interactive content element.";
    run.report("jsx-a11y/no-static-element-interactions", tag.node, message.into());
    Ok(())
}
