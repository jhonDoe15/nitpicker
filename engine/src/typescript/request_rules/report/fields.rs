//! Follows the classes that handlers take, field by field, and names the rules that validation never gets to.
use super::super::decorators::{Role, is_optional, is_rule, repeats_schema, role};
use super::super::lookup::{Found, Lookup, Shape, Whole};
use super::super::settings::Signs;
use super::{Findings, messages, say};
use std::collections::HashSet;

pub struct Fields<'c> {
    pub lookup: &'c Lookup,
    /// The names of classes that are, or may be, checked by a call.
    pub by_hand: &'c HashSet<String>,
}

/// What becomes of an object in a field.
enum Fate {
    /// Its rules run.
    Checked,
    /// Its rules do not run, and nothing else stops wrong values.
    Skipped(Miss),
    /// It is dropped, refused or checked in a way that cannot be read here.
    Unsure,
}

enum Miss {
    /// Nothing says that validation goes into the object.
    Nested { is_typed: bool },
    /// Nothing says which class to build.
    Typed,
}

/// A stored object: it is often sent as no more than its key, so the rules of its other fields are not meant.
fn is_reference(shape: &Shape) -> bool {
    let whole = shape.fields();
    let needed: Vec<&Whole> = whole
        .iter()
        .filter(|one| !one.field.is_optional && !one.decorators.iter().any(|mark| is_optional(mark)))
        .collect();
    let is_key = |one: &Whole| matches!(one.field.name.as_str(), "id" | "_id" | "uuid");
    let is_ruled = |one: &Whole| one.decorators.iter().any(|mark| is_rule(mark));
    needed.iter().any(|one| is_key(one)) && needed.iter().any(|one| !is_key(one) && is_ruled(one))
}

fn nested_message(whole: &Whole, nested: &Found, is_list: bool, miss: &Miss, signs: &Signs) -> String {
    let (field, class) = (&whole.field.name, &nested.class().name);
    let is_type_import = whole.file.links.imports.get(class).is_some_and(|import| import.is_type);
    let import = if is_type_import {
        format!(", and import `{class}` without `type`")
    } else {
        String::new()
    };
    match miss {
        Miss::Nested { is_typed } => messages::unnested(field, class, is_list, *is_typed, &import),
        Miss::Typed => messages::untyped(field, class, signs.strips_unruled, signs.refuses_unruled, &import),
    }
}

fn fate(whole: &Whole, is_list: bool, signs: &Signs) -> Fate {
    let roles: Vec<Role> = whole.decorators.iter().map(|mark| role(mark)).collect();
    let has = |wanted: Role| roles.contains(&wanted);
    let is_unruled = !has(Role::Nested) && !has(Role::Around);
    let is_dropped = (signs.keeps_exposed && !has(Role::Exposed))
        || (is_unruled && (signs.strips_unruled || signs.has_unknown_options));
    if has(Role::Other) || is_dropped {
        Fate::Unsure
    } else if !has(Role::Nested) {
        Fate::Skipped(Miss::Nested {
            is_typed: has(Role::Typed),
        })
    } else if has(Role::Typed) || (signs.implicit_conversion && !is_list) {
        Fate::Checked
    } else if signs.is_strict || signs.has_unknown_options {
        Fate::Unsure
    } else {
        Fate::Skipped(Miss::Typed)
    }
}

impl Fields<'_> {
    /// A class with rules of its own that nothing else in the application checks.
    pub fn is_ruled(&self, found: &Found, shape: &Shape) -> bool {
        let has_rules = shape.fields().iter().any(|whole| {
            whole
                .decorators
                .iter()
                .any(|mark| is_rule(mark) && !(whole.is_schema && repeats_schema(mark)))
        });
        has_rules && !self.is_apart(shape, found)
    }

    /// The class is stored, or the project calls class-validator for it.
    fn is_apart(&self, shape: &Shape, found: &Found) -> bool {
        shape.sources.iter().any(|source| source.found.class().is_stored) || self.by_hand.contains(&found.class().name)
    }

    fn is_reported(&self, nested: &Found) -> bool {
        let shape = self.lookup.shape(nested);
        self.is_ruled(nested, &shape) && !nested.class().is_open && !is_reference(&shape)
    }

    pub fn walk(&self, start: Found, signs: &Signs, findings: &mut Findings) {
        let mut open = vec![start];
        let mut seen = HashSet::new();
        while let Some(found) = open.pop() {
            let shape = self.lookup.shape(&found);
            if !seen.insert(found.key()) || self.is_apart(&shape, &found) {
                continue;
            }
            for whole in shape.fields() {
                let Some(held) = &whole.field.held else { continue };
                let Some(nested) = self.lookup.class(whole.file, &held.name) else {
                    continue;
                };
                match fate(&whole, held.is_list, signs) {
                    Fate::Checked => open.push(nested),
                    Fate::Skipped(miss) if !shape.is_open && self.is_reported(&nested) => {
                        let message = nested_message(&whole, &nested, held.is_list, &miss, signs);
                        let subject = format!("{}.{}", whole.class, whole.field.name);
                        say(findings, whole.file.path.clone(), whole.field.place, &subject, message);
                    }
                    Fate::Skipped(_) | Fate::Unsure => {}
                }
            }
        }
    }
}
