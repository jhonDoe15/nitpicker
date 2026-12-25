//! `no-unreadable-skipped-field`: a field of a type that derives both `Serialize` and
//! `Deserialize`, left out of the output by `skip_serializing_if` but read back without a default,
//! so the output it writes fails to read with "missing field".
use super::attrs::{Attributes, last};
use super::model::{Body, Container, Field, Serde, Shape, head, is_option};
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::rules::support::{View, in_test, report};

/// The rule id.
pub const UNREADABLE: &str = "no-unreadable-skipped-field";
const SKIP_IF: &str = "skip_serializing_if";
const DEFAULT: &str = "default";
/// Attributes after which a missing field or variant is not read at all, or read another way.
const NOT_READ: &[&str] = &[DEFAULT, "skip", "skip_deserializing", "flatten"];
/// Field attributes after which serde's derive fails on a missing field whatever its type.
const READ_WITH: &[&str] = &["with", "deserialize_with"];
/// Standard collections and strings, which fail to read from a missing field.
const STANDARD: &[&str] = &[
    "Vec",
    "VecDeque",
    "LinkedList",
    "BinaryHeap",
    "HashMap",
    "BTreeMap",
    "HashSet",
    "BTreeSet",
    "String",
];
/// Kinds of types that fail to read from a missing field.
const FAILING_KINDS: &[&str] = &[
    "primitive_type",
    "array_type",
    "tuple_type",
    "unit_type",
    "reference_type",
];

/// Reports skipped fields whose output cannot be read back.
pub struct UnreadableSkippedField;

/// Whether reading a field of this type fails when the field is missing. An `Option`, a type
/// written elsewhere or one that hands reading on (`transparent`, a hand-written impl) may read as
/// a value, so they are left out.
fn fails_when_missing(view: &View, serde: &Serde, ty: u32) -> bool {
    if FAILING_KINDS.contains(&view.kind(ty)) {
        return true;
    }
    let Some(path) = head(view, ty).filter(|_| !is_option(view, ty)) else {
        return false;
    };
    let name = last(path);
    let local = !path.contains("::") && serde.named(name).is_some_and(Container::reads_itself);
    STANDARD.contains(&name) || local
}

fn check_fields(view: &View, serde: &Serde, fields: &[Field], out: &mut Vec<Finding>) {
    for field in fields {
        let attributes = &field.attributes;
        let Some(test) = attributes.value(SKIP_IF).filter(|_| read(attributes)) else {
            continue;
        };
        let read_with = READ_WITH.iter().any(|key| attributes.has(key));
        if read_with || fails_when_missing(view, serde, field.ty) {
            let message = format!(
                "`{}` is left out of the output when `{test}` holds, and reading that output back \
                 fails with \"missing field\": add `default` to its `#[serde(..)]`.",
                field.name
            );
            report(view, field.node, UNREADABLE, message, out);
        }
    }
}

/// Whether a missing field or variant is read from the input at all.
fn read(attributes: &Attributes) -> bool {
    !NOT_READ.iter().any(|key| attributes.has(key))
}

/// Whether the container's derive both writes and reads it, with no container default.
fn round_trips(container: &Container) -> bool {
    let attributes = &container.attributes;
    attributes.derives("Serialize") && container.reads_itself() && !attributes.has(DEFAULT)
}

impl crate::engine::FileRule for UnreadableSkippedField {
    fn id(&self) -> &'static str {
        UNREADABLE
    }
    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        let view = View::of(file);
        let serde = Serde::of(&view);
        for container in &serde.containers {
            if !round_trips(container) || in_test(&view, container.node) {
                continue;
            }
            match &container.body {
                Body::Struct(Shape::Named(fields)) => check_fields(&view, &serde, fields, out),
                Body::Enum(variants) => {
                    for variant in variants.iter().filter(|variant| read(&variant.attributes)) {
                        if let Shape::Named(fields) = &variant.shape {
                            check_fields(&view, &serde, fields, out);
                        }
                    }
                }
                Body::Struct(_) => {}
            }
        }
    }
}
