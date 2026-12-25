//! `isInteractiveElement`, `isNonInteractiveElement` and `isSemanticRoleElement`: what an element is by the
//! aria-query and axobject-query schemas its tag and attributes match (`attributesComparator`).
use crate::typescript::rules::jsx_a11y::data::{Schema, tables};
use crate::typescript::rules::jsx_a11y::props::value::{Unsure, V};
use crate::typescript::rules::jsx_a11y::props::{Prop, literal_prop_value, prop_name};
use crate::typescript::rules::support::view::Node;
use std::collections::HashSet;
use std::sync::OnceLock;

/// The schemas one of the two helpers tests, in the order it tests them.
struct Schemas {
    interactive: Vec<&'static Schema>,
    non_interactive: Vec<&'static Schema>,
    objects: Vec<&'static Schema>,
}

/// The concrete roles on each side, as the helper divides them: `toolbar` counts as a widget and `progressbar` as
/// not; `isNonInteractiveElement` also leaves `generic` out of both.
fn divided(without_generic: bool) -> (HashSet<&'static str>, HashSet<&'static str>) {
    let concrete = tables()
        .roles
        .iter()
        .filter(|role| !role.is_abstract && !(without_generic && role.name == "generic"));
    let mut interactive: HashSet<&str> = concrete
        .clone()
        .filter(|role| role.name != "progressbar" && role.widget)
        .map(|role| role.name.as_str())
        .collect();
    let mut non_interactive: HashSet<&str> = concrete
        .filter(|role| role.name != "toolbar" && !role.widget)
        .map(|role| role.name.as_str())
        .collect();
    interactive.insert("toolbar");
    non_interactive.insert("progressbar");
    (interactive, non_interactive)
}

fn schemas(non_interactive_helper: bool) -> Schemas {
    let (interactive, non_interactive) = divided(non_interactive_helper);
    let roles = &tables().element_roles;
    let object_kinds: &[&str] = if non_interactive_helper {
        &["window", "structure"]
    } else {
        &["widget"]
    };
    let objects = tables().element_objects.iter().filter(|(_, names)| {
        names.iter().all(|name| {
            tables()
                .object_types
                .get(name)
                .is_some_and(|kind| object_kinds.contains(&kind.as_str()))
        })
    });
    Schemas {
        interactive: roles
            .iter()
            .filter(|(_, names)| names.iter().any(|name| interactive.contains(name.as_str())))
            .map(|(schema, _)| schema)
            .collect(),
        non_interactive: roles
            .iter()
            .filter(|(_, names)| names.iter().all(|name| non_interactive.contains(name.as_str())))
            .map(|(schema, _)| schema)
            .collect(),
        objects: objects.map(|(schema, _)| schema).collect(),
    }
}

fn interactive_schemas() -> &'static Schemas {
    static SCHEMAS: OnceLock<Schemas> = OnceLock::new();
    SCHEMAS.get_or_init(|| schemas(false))
}

fn non_interactive_schemas() -> &'static Schemas {
    static SCHEMAS: OnceLock<Schemas> = OnceLock::new();
    SCHEMAS.get_or_init(|| schemas(true))
}

/// `attributesComparator`: every attribute of the schema is an attribute of the element, of the schema's value when
/// it gives one. Names compare with their case.
fn attributes_match(wanted: &[(String, Option<String>)], attributes: &[Node]) -> Result<bool, Unsure> {
    for (name, value) in wanted {
        let mut found = false;
        for attribute in attributes.iter().filter(|attribute| attribute.is("JSXAttribute")) {
            if prop_name(*attribute)? != *name {
                continue;
            }
            match value.as_deref().filter(|value| !value.is_empty()) {
                Some(value) if literal_prop_value(Some(Prop::Attribute(*attribute)))? != V::text(value) => {}
                _ => {
                    found = true;
                    break;
                }
            }
        }
        if !found {
            return Ok(false);
        }
    }
    Ok(true)
}

fn any_matches(schemas: &[&Schema], element: &str, attributes: &[Node], skip_cells: bool) -> Result<bool, Unsure> {
    for schema in schemas {
        if schema.name == element
            && !(skip_cells && element == "td")
            && attributes_match(&schema.attributes, attributes)?
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// `isInteractiveElement`.
pub fn is_interactive_element(element: &str, attributes: &[Node]) -> Result<bool, Unsure> {
    if !tables().dom.contains_key(element) {
        return Ok(false);
    }
    let schemas = interactive_schemas();
    if any_matches(&schemas.interactive, element, attributes, false)? {
        return Ok(true);
    }
    if any_matches(&schemas.non_interactive, element, attributes, false)? {
        return Ok(false);
    }
    any_matches(&schemas.objects, element, attributes, false)
}

/// `isNonInteractiveElement`; a `header` is never one, and a `td` matches no schema.
pub fn is_non_interactive_element(element: &str, attributes: &[Node]) -> Result<bool, Unsure> {
    if !tables().dom.contains_key(element) || element == "header" {
        return Ok(false);
    }
    let schemas = non_interactive_schemas();
    if any_matches(&schemas.non_interactive, element, attributes, true)? {
        return Ok(true);
    }
    if any_matches(&schemas.interactive, element, attributes, true)? {
        return Ok(false);
    }
    any_matches(&schemas.objects, element, attributes, true)
}

/// `isSemanticRoleElement`: the element matches an axobject-query schema one of whose objects has the `role` prop's
/// value among its roles. A schema attribute with a value needs an attribute of that literal value.
pub fn is_semantic_role_element(element: &str, attributes: &[Node], role: &V) -> Result<bool, Unsure> {
    for (schema, objects) in &tables().element_objects {
        if schema.name != element || !concept_matches(&schema.attributes, attributes)? {
            continue;
        }
        let roles = objects
            .iter()
            .filter_map(|object| tables().object_roles.get(object))
            .flatten();
        if roles.into_iter().any(|name| *role == V::text(name.clone())) {
            return Ok(true);
        }
    }
    Ok(false)
}

fn concept_matches(wanted: &[(String, Option<String>)], attributes: &[Node]) -> Result<bool, Unsure> {
    for (name, value) in wanted {
        let mut found = false;
        for attribute in attributes.iter().filter(|attribute| attribute.is("JSXAttribute")) {
            if prop_name(*attribute)? != *name {
                continue;
            }
            found = match value {
                Some(value) => literal_prop_value(Some(Prop::Attribute(*attribute)))? == V::text(value.clone()),
                None => true,
            };
            if found {
                break;
            }
        }
        if !found {
            return Ok(false);
        }
    }
    Ok(true)
}
