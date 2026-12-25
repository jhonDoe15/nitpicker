//! `no-shadowed-untagged-variant`: a variant of a `#[serde(untagged)]` enum that serde never
//! produces, because an earlier variant reads every object it reads, or an earlier catch-all
//! (`serde_json::Value`) reads everything. Serde tries the variants in order and keeps the first
//! that reads the input.
use super::attrs::Attributes;
use super::model::{Body, Container, Field, Serde, Shape, Variant, head, is_option};
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::rules::support::{View, in_test, report};

/// The rule id.
pub const SHADOWED: &str = "no-shadowed-untagged-variant";
/// Types that read any input. `Box<RawValue>` is not one: it cannot read from the buffer an
/// untagged enum reads through.
const CATCH_ALL: &[&str] = &[
    "serde_json::Value",
    "serde_json::value::Value",
    "toml::Value",
    "toml::value::Value",
    "serde::de::IgnoredAny",
];
/// Attributes after which a field or variant no longer reads its own key with its own type.
const OPAQUE: &[&str] = &["flatten", "with", "deserialize_with", "alias"];
const SKIPPED: &[&str] = &["skip", "skip_deserializing"];
const DENIES: &str = "deny_unknown_fields";
const RENAME_ALL: &str = "rename_all";
const DEFAULT: &str = "default";

/// Reports untagged enum variants serde never produces.
pub struct ShadowedUntaggedVariant;

/// The key a field is read from: a name given by `rename`, or the field's own name under the
/// `rename_all` rule of its variant or struct.
#[derive(PartialEq)]
struct Key {
    name: String,
    rule: Option<String>,
}

/// A field as the shadowing test compares it: key, type text and whether it may be missing.
struct Slot {
    key: Key,
    ty: String,
    optional: bool,
}

/// The fields of an object-shaped variant, and whether it refuses keys it does not know.
struct Object {
    slots: Vec<Slot>,
    denies: bool,
}

fn has_any(attributes: &Attributes, keys: &[&str]) -> bool {
    keys.iter().any(|key| attributes.has(key))
}

/// The slots of named fields read under `rule`, every one optional when `defaulted`; none when a
/// field reads in a way the test cannot follow.
fn slots(view: &View, fields: &[Field], rule: Option<&str>, defaulted: bool) -> Option<Vec<Slot>> {
    let mut found = Vec::new();
    for field in fields.iter().filter(|field| !has_any(&field.attributes, SKIPPED)) {
        let attributes = &field.attributes;
        if has_any(attributes, OPAQUE) {
            return None;
        }
        let key = match attributes.value("rename") {
            Some(name) => Key {
                name: name.to_string(),
                rule: None,
            },
            None => Key {
                name: field.name.clone(),
                rule: rule.map(str::to_string),
            },
        };
        let optional = defaulted || attributes.has(DEFAULT) || is_option(view, field.ty);
        let ty = view.text(field.ty).split_whitespace().collect();
        found.push(Slot { key, ty, optional });
    }
    Some(found)
}

/// A variant as an object: its own named fields, or the fields of the struct of this file it
/// wraps. None for any other variant, and for a wrapped type written elsewhere, which this file
/// alone cannot answer for.
fn object(view: &View, serde: &Serde, owner: &Container, variant: &Variant) -> Option<Object> {
    if has_any(&variant.attributes, OPAQUE) {
        return None;
    }
    match &variant.shape {
        Shape::Named(fields) => {
            let own = variant.attributes.value(RENAME_ALL);
            let rule = own.or(owner.attributes.value("rename_all_fields"));
            let slots = slots(view, fields, rule, false)?;
            Some(Object {
                slots,
                denies: owner.attributes.has(DENIES),
            })
        }
        Shape::Tuple(fields) if fields.len() == 1 => {
            let wrapped = Some(fields[0].ty).filter(|ty| view.kind(*ty) == "type_identifier");
            let inner = serde.named(view.text(wrapped?))?;
            let Body::Struct(Shape::Named(fields)) = &inner.body else {
                return None;
            };
            let attributes = &inner.attributes;
            if !inner.reads_itself() || inner.generic {
                return None;
            }
            let rule = attributes.value(RENAME_ALL);
            let slots = slots(view, fields, rule, attributes.has(DEFAULT))?;
            Some(Object {
                slots,
                denies: attributes.has(DENIES),
            })
        }
        _ => None,
    }
}

/// Whether every object `later` reads also reads as `earlier`: `earlier` ignores unknown keys, and
/// each of its fields is a field of `later` with the same key and type, required in `later` where
/// it is required in `earlier`.
fn covers(earlier: &Object, later: &Object) -> bool {
    let matched =
        |slot: &Slot, other: &Slot| other.key == slot.key && other.ty == slot.ty && (slot.optional || !other.optional);
    let all = earlier
        .slots
        .iter()
        .all(|slot| later.slots.iter().any(|other| matched(slot, other)));
    !earlier.denies && all
}

/// Whether a variant wraps one type that reads any input.
fn catch_all(view: &View, serde: &Serde, variant: &Variant) -> bool {
    let Shape::Tuple(fields) = &variant.shape else {
        return false;
    };
    if fields.len() != 1 || has_any(&variant.attributes, OPAQUE) {
        return false;
    }
    let full = head(view, fields[0].ty).and_then(|path| serde.full(path));
    full.is_some_and(|path| CATCH_ALL.contains(&path.as_str()))
}

/// Reports a catch-all variant that has variants other than unit ones after it.
fn report_catch_all(view: &View, variant: &Variant, after: &[&Variant], out: &mut Vec<Finding>) {
    let later: Vec<String> = after
        .iter()
        .filter(|later| !matches!(later.shape, Shape::Unit))
        .map(|later| format!("`{}`", later.name))
        .collect();
    if later.is_empty() {
        return;
    }
    let message = format!(
        "`{}` reads any input, so serde never reaches the variants after it in this untagged \
         enum ({}): move it last.",
        variant.name,
        later.join(", ")
    );
    report(view, variant.node, SHADOWED, message, out);
}

/// Reports the variants of one untagged enum that serde never produces.
fn check_enum(view: &View, serde: &Serde, owner: &Container, out: &mut Vec<Finding>) {
    let Body::Enum(variants) = &owner.body else { return };
    let tried: Vec<&Variant> = variants
        .iter()
        .filter(|variant| !has_any(&variant.attributes, SKIPPED))
        .collect();
    let objects: Vec<Option<Object>> = tried
        .iter()
        .map(|variant| object(view, serde, owner, variant))
        .collect();
    for (at, variant) in tried.iter().enumerate() {
        if catch_all(view, serde, variant) {
            report_catch_all(view, variant, &tried[at + 1..], out);
            return;
        }
        let Some(object) = &objects[at] else { continue };
        let covered = |before: &usize| objects[*before].as_ref().is_some_and(|it| covers(it, object));
        let Some(before) = (0..at).find(covered) else { continue };
        let (later, first) = (&variant.name, &tried[before].name);
        let message = format!(
            "`{later}` is never produced: serde tries `{first}` first in this untagged enum, and \
             every object `{later}` reads also reads as `{first}`. Put the more specific variant \
             first."
        );
        report(view, variant.node, SHADOWED, message, out);
    }
}

impl crate::engine::FileRule for ShadowedUntaggedVariant {
    fn id(&self) -> &'static str {
        SHADOWED
    }
    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        let view = View::of(file);
        let serde = Serde::of(&view);
        let untagged = |owner: &&Container| owner.reads_itself() && owner.attributes.has("untagged");
        for owner in serde.containers.iter().filter(untagged) {
            if !in_test(&view, owner.node) {
                check_enum(&view, &serde, owner, out);
            }
        }
    }
}
