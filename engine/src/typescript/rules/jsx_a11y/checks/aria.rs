//! The rules on ARIA props and roles: `aria-props`, `aria-proptypes`, `aria-role`, `role-has-required-aria-props`,
//! `aria-unsupported-elements`, `role-supports-aria-props`, `prefer-tag-over-role` and `no-redundant-roles`.
use super::Tag;
use crate::typescript::rules::jsx_a11y::data::tables;
use crate::typescript::rules::jsx_a11y::props::value::{Unsure, V};
use crate::typescript::rules::jsx_a11y::props::{Prop, get_prop, literal_prop_value, prop_name, prop_value};
use crate::typescript::rules::jsx_a11y::traits::elements::is_semantic_role_element;
use crate::typescript::rules::jsx_a11y::traits::roles::{explicit_role, implicit_role, role_value};
use crate::typescript::rules::jsx_a11y::traits::suggest::suggestions;
use crate::typescript::rules::jsx_a11y::{Checked, Run};
use crate::typescript::rules::support::view::Node;
use crate::typescript::support::numbers::js_number;
use serde_json::Value as Json;
use std::fmt::Write as _;

pub fn attribute(run: &mut Run, node: Node, tag: &Tag) {
    run.attempt("jsx-a11y/aria-props", |run| aria_props(run, node));
    run.attempt("jsx-a11y/aria-proptypes", |run| aria_proptypes(run, node));
    run.attempt("jsx-a11y/aria-role", |run| aria_role(run, node));
    run.attempt("jsx-a11y/role-has-required-aria-props", |run| {
        required_props(run, node, tag)
    });
}

pub fn opening(run: &mut Run, tag: &Tag) {
    run.attempt("jsx-a11y/aria-unsupported-elements", |run| unsupported(run, tag));
    run.attempt("jsx-a11y/role-supports-aria-props", |run| supported_props(run, tag));
    run.attempt("jsx-a11y/prefer-tag-over-role", |run| tag_over_role(run, tag));
    run.attempt("jsx-a11y/no-redundant-roles", |run| redundant_role(run, tag));
}

fn aria_props(run: &mut Run, node: Node) -> Checked {
    let name = prop_name(node)?;
    if !name.starts_with("aria-") || tables().property(&name).is_some() {
        return Ok(());
    }
    let mut message = format!("{name}: This attribute is an invalid ARIA attribute.");
    let close = suggestions(&name, tables().aria.iter().map(|property| property.name.as_str()));
    if !close.is_empty() {
        let _ = write!(message, " Did you mean to use {}?", close.join(","));
    }
    run.report("jsx-a11y/aria-props", node, message);
    Ok(())
}

fn json_text(value: &Json) -> String {
    match value {
        Json::String(text) => text.clone(),
        Json::Number(number) => js_number(number.as_f64().unwrap_or(f64::NAN)),
        other => other.to_string(),
    }
}

fn permits(permitted: &[Json], value: &V) -> bool {
    permitted.iter().any(|allowed| match (allowed, value) {
        (Json::String(allowed), V::Str(value)) => allowed == value,
        (Json::Bool(allowed), V::Bool(value)) => allowed == value,
        _ => false,
    })
}

fn valid(value: &V, kind: &str, permitted: &[Json]) -> bool {
    match (kind, value) {
        ("boolean" | "tristate", V::Bool(_)) | ("string" | "id" | "idlist", V::Str(_)) => true,
        ("tristate", V::Str(text)) => text == "mixed",
        ("integer" | "number", value) => !matches!(value, V::Bool(_)) && !value.number().is_nan(),
        ("token", V::Str(text)) => permits(permitted, &V::text(text.to_lowercase())),
        ("token", value) => permits(permitted, value),
        ("tokenlist", V::Str(text)) => text
            .split(' ')
            .all(|token| permits(permitted, &V::text(token.to_lowercase()))),
        _ => false,
    }
}

fn type_message(name: &str, kind: &str, permitted: &[Json]) -> String {
    let values = permitted.iter().map(json_text).collect::<Vec<_>>().join(",");
    match kind {
        "tristate" => format!("The value for {name} must be a boolean or the string \"mixed\"."),
        "token" => format!("The value for {name} must be a single token from the following: {values}."),
        "tokenlist" => {
            format!("The value for {name} must be a list of one or more tokens from the following: {values}.")
        }
        "idlist" => format!("The value for {name} must be a list of strings that represent DOM element IDs (idlist)"),
        "id" => format!("The value for {name} must be a string that represents a DOM element ID"),
        _ => format!("The value for {name} must be a {kind}."),
    }
}

fn aria_proptypes(run: &mut Run, node: Node) -> Checked {
    let name = prop_name(node)?;
    let lower = name.to_lowercase();
    let Some(property) = tables().property(&lower).filter(|_| lower.starts_with("aria-")) else {
        return Ok(());
    };
    let prop = Some(Prop::Attribute(node));
    if prop_value(prop)?.is_nullish() {
        return Ok(());
    }
    let value = literal_prop_value(prop)?;
    if value == V::Null || valid(&value, &property.kind, &property.values) {
        return Ok(());
    }
    run.report(
        "jsx-a11y/aria-proptypes",
        node,
        type_message(&name, &property.kind, &property.values),
    );
    Ok(())
}

fn aria_role(run: &mut Run, node: Node) -> Checked {
    if prop_name(node)?.to_uppercase() != "ROLE" {
        return Ok(());
    }
    let value = literal_prop_value(Some(Prop::Attribute(node)))?;
    if value.is_nullish() {
        return Ok(());
    }
    let valid = value
        .string()
        .split(' ')
        .all(|name| tables().role(name).is_some_and(|role| !role.is_abstract));
    if !valid {
        run.report(
            "jsx-a11y/aria-role",
            node,
            "Elements with ARIA roles must use a valid, non-abstract ARIA role.".into(),
        );
    }
    Ok(())
}

fn required_props(run: &mut Run, node: Node, tag: &Tag) -> Checked {
    if prop_name(node)?.to_lowercase() != "role" || !tag.is_dom()? {
        return Ok(());
    }
    let value = literal_prop_value(Some(Prop::Attribute(node)))?;
    if value.is_nullish() {
        return Ok(());
    }
    let lower = value.string().to_lowercase();
    let named: Vec<&str> = lower.split(' ').filter(|name| tables().role(name).is_some()).collect();
    if is_semantic_role_element(tag.kind()?, &tag.attributes, &role_value(&tag.attributes)?)? {
        return Ok(());
    }
    for name in named {
        let Some(role) = tables().role(name).filter(|role| !role.required.is_empty()) else {
            continue;
        };
        let mut present = true;
        for required in &role.required {
            present = present && get_prop(&tag.attributes, required)?.is_some();
        }
        if !present {
            let message = format!(
                "Elements with the ARIA role \"{name}\" must have the following attributes defined: {}",
                role.required.join(",").to_lowercase()
            );
            run.report("jsx-a11y/role-has-required-aria-props", node, message);
        }
    }
    Ok(())
}

fn unsupported(run: &mut Run, tag: &Tag) -> Checked {
    if tables().dom.get(tag.kind()?) != Some(&true) {
        return Ok(());
    }
    for attribute in tag
        .attributes
        .iter()
        .filter(|attribute| !attribute.is("JSXSpreadAttribute"))
    {
        let name = prop_name(*attribute)?.to_lowercase();
        if name == "role" || tables().property(&name).is_some() {
            let message = format!(
                "This element does not support ARIA roles, states and properties. Try removing the prop '{name}'."
            );
            run.report("jsx-a11y/aria-unsupported-elements", tag.node, message);
        }
    }
    Ok(())
}

fn supported_props(run: &mut Run, tag: &Tag) -> Checked {
    let kind = tag.kind()?;
    let role = get_prop(&tag.attributes, "role")?;
    let value = match role {
        Some(prop) => literal_prop_value(Some(prop))?,
        None => implicit_role(kind, &tag.attributes)?.map_or(V::Null, V::Str),
    };
    let implicit = value.truthy() && role.is_none();
    let V::Str(name) = value else { return Ok(()) };
    let Some(known) = tables().role(&name) else {
        return Ok(());
    };
    for attribute in tag
        .attributes
        .iter()
        .filter(|attribute| !attribute.is("JSXSpreadAttribute"))
    {
        if prop_value(Some(Prop::Attribute(*attribute)))?.is_nullish() {
            continue;
        }
        let attribute_name = prop_name(*attribute)?;
        if tables().property(&attribute_name).is_none() || known.props.contains(&attribute_name) {
            continue;
        }
        let message = if implicit {
            format!(
                "The attribute {attribute_name} is not supported by the role {name}. This role is implicit on the element {kind}."
            )
        } else {
            format!("The attribute {attribute_name} is not supported by the role {name}.")
        };
        run.report("jsx-a11y/role-supports-aria-props", tag.node, message);
    }
    Ok(())
}

/// `getLastPropValue`: the last space-separated word of the `role` prop, `None` when the rule stops there.
fn last_role(tag: &Tag) -> Result<Option<String>, Unsure> {
    match prop_value(get_prop(&tag.attributes, "role")?)? {
        V::Str(text) => {
            Ok(Some(text.rsplit(' ').next().unwrap_or_default().to_string()).filter(|role| !role.is_empty()))
        }
        value if !value.truthy() => Ok(None),
        V::Array(items) if !items.contains(&V::text(" ")) => Ok(None),
        _ => Err(Unsure),
    }
}

fn format_tag((name, attributes): &(String, Option<Vec<(String, Option<String>)>>)) -> Result<String, Unsure> {
    let Some(attributes) = attributes else {
        return Ok(format!("<{name}>"));
    };
    let (attribute, value) = attributes.first().ok_or(Unsure)?;
    let value = value
        .as_deref()
        .filter(|value| !value.is_empty())
        .map_or("...".to_string(), |value| format!("\"{value}\""));
    Ok(format!("<{name} {attribute}={value}>"))
}

/// A `role` written as an expression that is not a literal: the value is decided at run time.
fn computed_role(tag: &Tag) -> Result<bool, Unsure> {
    let expression = get_prop(&tag.attributes, "role")?.and_then(|prop| prop.container_expression());
    Ok(expression.is_some_and(|expression| {
        !expression.is("Literal") && !(expression.is("TemplateLiteral") && expression.nodes("expressions").is_empty())
    }))
}

/// Not in eslint-plugin-jsx-a11y-x: only a DOM element with a literal role is reported; a component passes the role
/// on to whatever element it renders, so the advice to use another tag cannot be followed at its call site.
fn tag_over_role(run: &mut Run, tag: &Tag) -> Checked {
    if !tag.is_dom()? || computed_role(tag)? {
        return Ok(());
    }
    let Some(role) = last_role(tag)? else { return Ok(()) };
    let Some(tags) = tables().role_elements.get(&role) else {
        return Ok(());
    };
    let kind = tag.kind()?;
    if tags.iter().any(|(name, _)| name == kind) {
        return Ok(());
    }
    let formatted = tags.iter().map(format_tag).collect::<Result<Vec<_>, _>>()?;
    let text = match formatted.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{}, or {last}", rest.join(", ")),
        _ => formatted.join(""),
    };
    let message = format!("Use {text} instead of the \"{role}\" role to ensure accessibility across all devices.");
    run.report("jsx-a11y/prefer-tag-over-role", tag.node, message);
    Ok(())
}

fn redundant_role(run: &mut Run, tag: &Tag) -> Checked {
    let kind = tag.kind()?;
    let implicit = implicit_role(kind, &tag.attributes)?;
    let explicit = explicit_role(&tag.attributes)?;
    let Some(implicit) = implicit else { return Ok(()) };
    if explicit.as_deref() != Some(implicit.as_str()) || (kind == "nav" && implicit == "navigation") {
        return Ok(());
    }
    let message = format!(
        "The element {kind} has an implicit role of {}. Defining this explicitly is redundant and should be avoided.",
        implicit.to_lowercase()
    );
    run.report("jsx-a11y/no-redundant-roles", tag.node, message);
    Ok(())
}
