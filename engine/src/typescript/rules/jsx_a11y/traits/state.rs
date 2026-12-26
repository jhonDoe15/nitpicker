//! What an element's props say about its state: `getTabIndex`, `isFocusable`, `isDisabledElement`,
//! `isHiddenFromScreenReader`, `isContentEditable` and `isNonLiteralProperty`.
use super::elements::is_interactive_element;
use crate::typescript::rules::jsx_a11y::props::extract::text_of;
use crate::typescript::rules::jsx_a11y::props::value::{Unsure, V, binary};
use crate::typescript::rules::jsx_a11y::props::{Prop, get_prop, literal_prop_value, prop_value};
use crate::typescript::rules::support::view::Node;

/// `getTabIndex`: an integer written as a literal, `undefined` for any other literal, and the prop's value when it
/// is not a literal.
pub fn tab_index(prop: Option<Prop>) -> Result<V, Unsure> {
    let literal = literal_prop_value(prop)?;
    match &literal {
        V::Str(text) if text.is_empty() => return Ok(V::Undefined),
        V::Str(_) | V::Num(_) => {
            let number = literal.number();
            let integer = number.is_finite() && number.fract() == 0.0;
            return Ok(if integer { V::Num(number) } else { V::Undefined });
        }
        V::Bool(_) => return Ok(V::Undefined),
        _ => {}
    }
    prop_value(prop)
}

fn at_least_zero(value: &V) -> Result<bool, Unsure> {
    Ok(binary(">=", value, &V::Num(0.0))?.truthy())
}

/// `isFocusable`.
pub fn is_focusable(element: &str, attributes: &[Node]) -> Result<bool, Unsure> {
    let index = tab_index(get_prop(attributes, "tabIndex")?)?;
    if is_interactive_element(element, attributes)? {
        return Ok(index == V::Undefined || at_least_zero(&index)?);
    }
    at_least_zero(&index)
}

/// `isDisabledElement`.
pub fn is_disabled(attributes: &[Node]) -> Result<bool, Unsure> {
    let disabled = get_prop(attributes, "disabled")?;
    if disabled.is_some() && prop_value(disabled)? != V::Undefined {
        return Ok(true);
    }
    let aria = get_prop(attributes, "aria-disabled")?;
    Ok(aria.is_some() && literal_prop_value(aria)? == V::Bool(true))
}

/// `isHiddenFromScreenReader`: `aria-hidden` true, or an `input` of type `hidden`.
pub fn is_hidden(element: &str, attributes: &[Node]) -> Result<bool, Unsure> {
    if element.to_uppercase() == "INPUT" {
        match literal_prop_value(get_prop(attributes, "type")?)? {
            V::Str(text) if text.to_uppercase() == "HIDDEN" => return Ok(true),
            value if value.truthy() && value.as_str().is_none() => return Err(Unsure),
            _ => {}
        }
    }
    Ok(prop_value(get_prop(attributes, "aria-hidden")?)? == V::Bool(true))
}

/// `isContentEditable`: a `contentEditable` written as the string literal `"true"`.
pub fn is_content_editable(attributes: &[Node]) -> Result<bool, Unsure> {
    let Some(value) = get_prop(attributes, "contentEditable")?.and_then(|prop| prop.value_node()) else {
        return Ok(false);
    };
    Ok(value.is("Literal") && text_of(value, "raw")? == "\"true\"")
}

/// `isNonLiteralProperty`: the prop is there with a value that is not a literal, `undefined` or text.
pub fn is_non_literal(attributes: &[Node], name: &str) -> Result<bool, Unsure> {
    let Some(prop) = get_prop(attributes, name)? else {
        return Ok(false);
    };
    let Some(value) = prop.value_node() else {
        return Ok(false);
    };
    if value.is("Literal") {
        return Ok(false);
    }
    if let Some(expression) = prop.container_expression() {
        if expression.is("Identifier") && text_of(expression, "name")? == "undefined" {
            return Ok(false);
        }
        if expression.is("JSXText") {
            return Ok(false);
        }
    }
    Ok(true)
}
