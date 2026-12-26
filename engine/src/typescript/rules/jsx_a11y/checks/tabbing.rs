//! The rules on focus and keyboard use: `tabindex-no-positive`, `no-autofocus`, `scope`, `no-access-key`,
//! `no-noninteractive-tabindex`, `aria-activedescendant-has-tabindex`, `no-aria-hidden-on-focusable`,
//! `interactive-supports-focus` and `no-distracting-elements`.
use super::Tag;
use crate::typescript::rules::jsx_a11y::props::value::{V, binary};
use crate::typescript::rules::jsx_a11y::props::{
    Prop, get_prop, has_any_prop, literal_prop_value, prop_name, prop_value,
};
use crate::typescript::rules::jsx_a11y::traits::elements::{is_interactive_element, is_non_interactive_element};
use crate::typescript::rules::jsx_a11y::traits::roles::{
    is_interactive_role, is_non_interactive_role, is_presentation_role,
};
use crate::typescript::rules::jsx_a11y::traits::state::{
    is_disabled, is_focusable, is_hidden, is_non_literal, tab_index,
};
use crate::typescript::rules::jsx_a11y::{Checked, Run};
use crate::typescript::rules::support::fixes::{Edit, Fixes, Suggestion};
use crate::typescript::rules::support::view::Node;

/// `eventHandlersByType.mouse` and `.keyboard` of jsx-ast-utils-x.
const POINTER_AND_KEY_HANDLERS: [&str; 22] = [
    "onClick",
    "onContextMenu",
    "onDblClick",
    "onDoubleClick",
    "onDrag",
    "onDragEnd",
    "onDragEnter",
    "onDragExit",
    "onDragLeave",
    "onDragOver",
    "onDragStart",
    "onDrop",
    "onMouseDown",
    "onMouseEnter",
    "onMouseLeave",
    "onMouseMove",
    "onMouseOut",
    "onMouseOver",
    "onMouseUp",
    "onKeyDown",
    "onKeyPress",
    "onKeyUp",
];

/// The preset's `tabbable` option of `interactive-supports-focus`.
const TABBABLE: [&str; 7] = [
    "button",
    "checkbox",
    "link",
    "searchbox",
    "spinbutton",
    "switch",
    "textbox",
];

pub fn attribute(run: &mut Run, node: Node, tag: &Tag) {
    run.attempt("jsx-a11y/tabindex-no-positive", |run| positive_tab_index(run, node));
    run.attempt("jsx-a11y/no-autofocus", |run| autofocus(run, node));
    run.attempt("jsx-a11y/scope", |run| scope(run, node, tag));
}

pub fn opening(run: &mut Run, tag: &Tag) {
    run.attempt("jsx-a11y/no-access-key", |run| access_key(run, tag));
    run.attempt("jsx-a11y/no-noninteractive-tabindex", |run| {
        non_interactive_tab_index(run, tag)
    });
    run.attempt("jsx-a11y/aria-activedescendant-has-tabindex", |run| {
        active_descendant(run, tag)
    });
    run.attempt("jsx-a11y/no-aria-hidden-on-focusable", |run| hidden_focusable(run, tag));
    run.attempt("jsx-a11y/interactive-supports-focus", |run| supports_focus(run, tag));
    run.attempt("jsx-a11y/no-distracting-elements", |run| distracting(run, tag));
}

fn positive_tab_index(run: &mut Run, node: Node) -> Checked {
    if prop_name(node)?.to_uppercase() != "TABINDEX" {
        return Ok(());
    }
    let value = literal_prop_value(Some(Prop::Attribute(node)))?.number();
    if !value.is_nan() && value > 0.0 {
        run.report(
            "jsx-a11y/tabindex-no-positive",
            node,
            "Avoid positive integer values for tabIndex.".into(),
        );
    }
    Ok(())
}

fn autofocus(run: &mut Run, node: Node) -> Checked {
    if prop_name(node)? != "autoFocus" {
        return Ok(());
    }
    let value = prop_value(Some(Prop::Attribute(node)))?;
    if value != V::Bool(false) && value != V::text("false") {
        let message =
            "The autoFocus prop should not be enabled, as it can reduce usability and accessibility for users.";
        run.report("jsx-a11y/no-autofocus", node, message.into());
    }
    Ok(())
}

fn scope(run: &mut Run, node: Node, tag: &Tag) -> Checked {
    if prop_name(node)?.to_uppercase() != "SCOPE" || !tag.is_dom()? || tag.kind()?.to_uppercase() == "TH" {
        return Ok(());
    }
    run.report(
        "jsx-a11y/scope",
        node,
        "The scope prop can only be used on <th> elements.".into(),
    );
    Ok(())
}

fn access_key(run: &mut Run, tag: &Tag) -> Checked {
    let prop = get_prop(&tag.attributes, "accesskey")?;
    if prop.is_some() && prop_value(prop)?.truthy() {
        let message = "No access key attribute allowed. Inconsistencies between keyboard shortcuts and keyboard \
                       commands used by screen readers and keyboard-only users create a11y complications.";
        run.report("jsx-a11y/no-access-key", tag.node, message.into());
    }
    Ok(())
}

fn non_interactive_tab_index(run: &mut Run, tag: &Tag) -> Checked {
    let attributes = &tag.attributes;
    let prop = get_prop(attributes, "tabIndex")?;
    let index = tab_index(prop)?;
    if index == V::Undefined {
        return Ok(());
    }
    let role = literal_prop_value(get_prop(attributes, "role")?)?;
    if !tag.is_dom()? || role == V::text("tabpanel") || is_non_literal(attributes, "role")? {
        return Ok(());
    }
    if is_interactive_element(tag.kind()?, attributes)? || is_interactive_role(attributes)? {
        return Ok(());
    }
    if binary(">=", &index, &V::Num(0.0))?.truthy()
        && let Some(prop) = prop
    {
        run.report(
            "jsx-a11y/no-noninteractive-tabindex",
            prop.node(),
            "`tabIndex` should only be declared on interactive elements.".into(),
        );
    }
    Ok(())
}

fn active_descendant(run: &mut Run, tag: &Tag) -> Checked {
    let attributes = &tag.attributes;
    if get_prop(attributes, "aria-activedescendant")?.is_none() || !tag.is_dom()? {
        return Ok(());
    }
    let index = tab_index(get_prop(attributes, "tabIndex")?)?;
    if is_interactive_element(tag.kind()?, attributes)? && index == V::Undefined {
        return Ok(());
    }
    if !binary(">=", &index, &V::Num(-1.0))?.truthy() {
        let message = "An element that manages focus with `aria-activedescendant` must have a tabindex";
        run.report("jsx-a11y/aria-activedescendant-has-tabindex", tag.node, message.into());
    }
    Ok(())
}

fn hidden_focusable(run: &mut Run, tag: &Tag) -> Checked {
    let kind = tag.kind()?;
    if prop_value(get_prop(&tag.attributes, "aria-hidden")?)? == V::Bool(true) && is_focusable(kind, &tag.attributes)? {
        run.report(
            "jsx-a11y/no-aria-hidden-on-focusable",
            tag.node,
            "aria-hidden=\"true\" must not be set on focusable elements.".into(),
        );
    }
    Ok(())
}

fn tab_index_suggestion(name: Node, value: &str) -> Suggestion {
    let edit = Edit::insert(name.end(), format!(" tabIndex={{{value}}}"));
    Suggestion {
        message_id: format!("tabIndex={value}"),
        data: None,
        edits: vec![edit],
    }
}

fn supports_focus(run: &mut Run, tag: &Tag) -> Checked {
    let attributes = &tag.attributes;
    let kind = tag.kind()?;
    let interactive_props = has_any_prop(attributes, &POINTER_AND_KEY_HANDLERS)?;
    let has_tab_index = tab_index(get_prop(attributes, "tabIndex")?)? != V::Undefined;
    if !tag.is_dom()?
        || !interactive_props
        || is_disabled(attributes)?
        || is_hidden(kind, attributes)?
        || is_presentation_role(attributes)?
    {
        return Ok(());
    }
    let unfocusable = is_interactive_role(attributes)?
        && !is_interactive_element(kind, attributes)?
        && !is_non_interactive_element(kind, attributes)?
        && !is_non_interactive_role(kind, attributes)?
        && !has_tab_index;
    if !unfocusable {
        return Ok(());
    }
    let role = literal_prop_value(get_prop(attributes, "role")?)?;
    let name = tag.node.node("name").unwrap_or(tag.node);
    let tabbable = TABBABLE.iter().any(|allowed| role == V::text(*allowed));
    let (message, suggest) = if tabbable {
        (
            format!(
                "Elements with the '{}' interactive role must be tabbable.",
                role.string()
            ),
            vec![tab_index_suggestion(name, "0")],
        )
    } else {
        let suggest = vec![tab_index_suggestion(name, "0"), tab_index_suggestion(name, "-1")];
        (
            format!(
                "Elements with the '{}' interactive role must be focusable.",
                role.string()
            ),
            suggest,
        )
    };
    run.report_offering(
        "jsx-a11y/interactive-supports-focus",
        tag.node,
        message,
        &Fixes {
            fix: Vec::new(),
            suggest,
        },
    );
    Ok(())
}

fn distracting(run: &mut Run, tag: &Tag) -> Checked {
    let kind = tag.kind()?;
    if kind == "marquee" || kind == "blink" {
        let message =
            format!("Do not use <{kind}> elements as they can create visual accessibility issues and are deprecated.");
        run.report("jsx-a11y/no-distracting-elements", tag.node, message);
    }
    Ok(())
}
