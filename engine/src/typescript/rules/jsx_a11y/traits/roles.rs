//! The plugin's role helpers: `getExplicitRole`, `getImplicitRole` (with `implicitRoles/`), `isInteractiveRole`,
//! `isNonInteractiveRole`, `isAbstractRole` and `isPresentationRole`.
use crate::typescript::rules::jsx_a11y::data::tables;
use crate::typescript::rules::jsx_a11y::props::value::{Unsure, V, less_than};
use crate::typescript::rules::jsx_a11y::props::{get_prop, literal_prop_value};
use crate::typescript::rules::support::view::Node;

/// The role of the `role` prop as `getLiteralPropValue` reads it.
pub fn role_value(attributes: &[Node]) -> Result<V, Unsure> {
    literal_prop_value(get_prop(attributes, "role")?)
}

/// `getExplicitRole`: the `role` prop, lower case, when it names a role.
pub fn explicit_role(attributes: &[Node]) -> Result<Option<String>, Unsure> {
    let Some(role) = role_value(attributes)?.as_str().map(str::to_lowercase) else {
        return Ok(None);
    };
    Ok(tables().role(&role).map(|_| role))
}

fn type_value(attributes: &[Node], name: &str) -> Result<Option<V>, Unsure> {
    match get_prop(attributes, name)? {
        Some(prop) => literal_prop_value(Some(prop)).map(Some),
        None => Ok(None),
    }
}

fn upper_type(attributes: &[Node]) -> Result<Option<String>, Unsure> {
    Ok(
        type_value(attributes, "type")?.map(|value| match value.truthy().then_some(value) {
            Some(V::Str(text)) => text.to_uppercase(),
            _ => String::new(),
        }),
    )
}

fn has_href(attributes: &[Node]) -> Result<&'static str, Unsure> {
    Ok(if get_prop(attributes, "href")?.is_some() {
        "link"
    } else {
        ""
    })
}

fn image(attributes: &[Node]) -> Result<&'static str, Unsure> {
    if type_value(attributes, "alt")? == Some(V::text("")) {
        return Ok("");
    }
    let svg = match type_value(attributes, "src")? {
        None | Some(V::Undefined | V::Null) => false,
        Some(V::Str(text)) => text.contains(".svg"),
        Some(V::Array(items)) => items.contains(&V::text(".svg")),
        Some(_) => return Err(Unsure),
    };
    Ok(if svg { "" } else { "img" })
}

fn input(attributes: &[Node]) -> Result<&'static str, Unsure> {
    Ok(match upper_type(attributes)?.as_deref() {
        Some("BUTTON" | "IMAGE" | "RESET" | "SUBMIT") => "button",
        Some("CHECKBOX") => "checkbox",
        Some("RADIO") => "radio",
        Some("RANGE") => "slider",
        _ => "textbox",
    })
}

fn menu(attributes: &[Node]) -> Result<&'static str, Unsure> {
    Ok(match type_value(attributes, "type")? {
        Some(V::Str(text)) if text.to_uppercase() == "TOOLBAR" => "toolbar",
        Some(value) if value.truthy() && value.as_str().is_none() => return Err(Unsure),
        _ => "",
    })
}

fn menu_item(attributes: &[Node]) -> Result<&'static str, Unsure> {
    Ok(match upper_type(attributes)?.as_deref() {
        Some("COMMAND") => "menuitem",
        Some("CHECKBOX") => "menuitemcheckbox",
        Some("RADIO") => "menuitemradio",
        _ => "",
    })
}

fn select(attributes: &[Node]) -> Result<&'static str, Unsure> {
    if type_value(attributes, "multiple")?.is_some_and(|value| value.truthy()) {
        return Ok("listbox");
    }
    let size = type_value(attributes, "size")?.unwrap_or(V::Undefined);
    Ok(if less_than(&V::Num(1.0), &size) == Some(true) {
        "listbox"
    } else {
        "combobox"
    })
}

/// The implicit role `implicitRoles/<type>.js` gives, before it is checked against the roles.
fn implicit(element: &str, attributes: &[Node]) -> Result<&'static str, Unsure> {
    Ok(match element {
        "a" | "area" | "link" => has_href(attributes)?,
        "article" => "article",
        "aside" => "complementary",
        "body" => "document",
        "button" => "button",
        "datalist" => "listbox",
        "details" => "group",
        "dialog" => "dialog",
        "form" => "form",
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => "heading",
        "hr" => "separator",
        "img" => image(attributes)?,
        "input" => input(attributes)?,
        "li" => "listitem",
        "menu" => menu(attributes)?,
        "menuitem" => menu_item(attributes)?,
        "meter" | "progress" => "progressbar",
        "nav" => "navigation",
        "ol" | "ul" => "list",
        "option" => "option",
        "output" => "status",
        "section" => "region",
        "select" => select(attributes)?,
        "tbody" | "tfoot" | "thead" => "rowgroup",
        "textarea" => "textbox",
        _ => "",
    })
}

/// `getImplicitRole`. A type named for an `Object.prototype` member calls that member with the attributes: no role,
/// or a throw for `__proto__` and the `__define*__` methods.
pub fn implicit_role(element: &str, attributes: &[Node]) -> Result<Option<String>, Unsure> {
    if matches!(element, "__proto__" | "__defineGetter__" | "__defineSetter__") {
        return Err(Unsure);
    }
    let role = implicit(element, attributes)?;
    Ok(tables().role(role).map(|_| role.to_string()))
}

/// The roles a `role` value names: its space-separated words, lower case, that are roles.
fn named_roles(value: &V) -> Vec<String> {
    let text = value.string().to_lowercase();
    text.split(' ')
        .filter(|name| tables().role(name).is_some())
        .map(str::to_string)
        .collect()
}

/// `isInteractiveRole`: the first role the prop names descends from `widget`, or is `toolbar`.
pub fn is_interactive_role(attributes: &[Node]) -> Result<bool, Unsure> {
    let value = role_value(attributes)?;
    if value.is_nullish() {
        return Ok(false);
    }
    Ok(named_roles(&value).first().is_some_and(|first| {
        first == "toolbar"
            || tables()
                .role(first)
                .is_some_and(|role| !role.is_abstract && role.widget)
    }))
}

/// `isNonInteractiveRole`, for a DOM element: the first role the prop names is concrete and not a widget.
pub fn is_non_interactive_role(element: &str, attributes: &[Node]) -> Result<bool, Unsure> {
    if !tables().dom.contains_key(element) {
        return Ok(false);
    }
    let value = role_value(attributes)?;
    Ok(named_roles(&value).first().is_some_and(|first| {
        tables()
            .role(first)
            .is_some_and(|role| !role.is_abstract && !role.widget)
    }))
}

/// `isAbstractRole`, for a DOM element.
pub fn is_abstract_role(element: &str, attributes: &[Node]) -> Result<bool, Unsure> {
    if !tables().dom.contains_key(element) {
        return Ok(false);
    }
    Ok(match role_value(attributes)? {
        V::Str(role) => tables().role(&role).is_some_and(|role| role.is_abstract),
        _ => false,
    })
}

/// `isPresentationRole`.
pub fn is_presentation_role(attributes: &[Node]) -> Result<bool, Unsure> {
    Ok(matches!(role_value(attributes)?, V::Str(role) if role == "presentation" || role == "none"))
}
