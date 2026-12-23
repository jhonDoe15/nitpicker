//! `no-handwritten-derive` (#5065): a hand-written `Clone`, `Copy`, `PartialEq` or `Hash` impl of a struct without
//! generics that does, field by field, what `#[derive]` would do. Anything the reading is unsure of is left alone.
mod body;

use super::{child_of_kind, only_attributes};
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::rules::serde::attrs::Attributes;
use crate::rust::rules::serde::model::Serde;
use crate::rust::rules::support::{View, in_test, report};

pub const ID: &str = "no-handwritten-derive";
const IMPL_PLAIN: &[&str] = &["doc", "allow", "expect"];
/// Struct attributes that add no field and change no impl. Any other may be a macro that rewrites the struct.
const STRUCT_PLAIN: &[&str] = &[
    "derive",
    "repr",
    "allow",
    "expect",
    "doc",
    "must_use",
    "serde",
    "non_exhaustive",
    "cfg",
    "deprecated",
];

pub struct HandwrittenDerive;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Trait {
    Clone,
    Copy,
    PartialEq,
    Hash,
}

impl Trait {
    fn name(self) -> &'static str {
        match self {
            Trait::Clone => "Clone",
            Trait::Copy => "Copy",
            Trait::PartialEq => "PartialEq",
            Trait::Hash => "Hash",
        }
    }
}

/// The fields of a struct by the name `self.<name>` reads them with, in declaration order.
pub(super) struct Struct {
    pub name: String,
    pub fields: Vec<String>,
    pub tuple: bool,
    pub types: Vec<String>,
    pub derives_copy: bool,
    pub derives_clone: bool,
    pub derives_eq: bool,
}

/// The standard trait an impl names, through the file's `use` lines; a trait of the same name from elsewhere is none.
fn standard(view: &View, written: u32, local: &[&str]) -> Option<Trait> {
    if !matches!(view.kind(written), "type_identifier" | "scoped_type_identifier") {
        return None;
    }
    let text = view.text(written);
    let name = text.rsplit("::").next()?;
    let found = [Trait::Clone, Trait::Copy, Trait::PartialEq, Trait::Hash]
        .into_iter()
        .find(|known| known.name() == name)?;
    let ours = |path: &str| {
        let path = path.trim_start_matches("::");
        path.starts_with("std::") || path.starts_with("core::")
    };
    let standard = match Serde::of(view).full(text) {
        Some(path) => ours(&path),
        None => !text.contains("::") && found != Trait::Hash,
    };
    (standard && !local.contains(&name)).then_some(found)
}

/// The one struct with the name among the siblings of an impl, if derive could be written on it.
fn target(view: &View, holder: u32, name: &str) -> Option<Struct> {
    let mut structs = view.children(holder).iter().copied().filter(|node| {
        view.kind(*node) == "struct_item" && view.field(*node, "name").is_some_and(|own| view.text(own) == name)
    });
    let item = structs.next().filter(|_| structs.next().is_none())?;
    let packed = crate::rust::rules::support::attributes(view, item)
        .iter()
        .any(|text| text.contains("packed"));
    if view.field(item, "type_parameters").is_some() || packed || !only_attributes(view, item, STRUCT_PLAIN) {
        return None;
    }
    let attributes = Attributes::of(view, item);
    let mut found = Struct {
        name: name.to_string(),
        fields: Vec::new(),
        tuple: false,
        types: Vec::new(),
        derives_copy: attributes.derives("Copy"),
        derives_clone: attributes.derives("Clone"),
        derives_eq: attributes.derives("PartialEq"),
    };
    let Some(body) = view.field(item, "body") else {
        return Some(found);
    };
    found.tuple = view.kind(body) != "field_declaration_list";
    for child in view.children(body).iter().copied() {
        match view.kind(child) {
            "attribute_item" if view.text(child).contains("cfg") => return None,
            "field_declaration" => {
                found.fields.push(view.text(view.field(child, "name")?).to_string());
                found.types.push(view.text(view.field(child, "type")?).to_string());
            }
            _ if found.tuple && view.nodes[child as usize].field == Some("type") => {
                found.fields.push(found.fields.len().to_string());
                found.types.push(view.text(child).to_string());
            }
            _ => {}
        }
    }
    Some(found)
}

/// An impl that derive could stand for, and whether it already does what derive writes.
struct Judged {
    item: u32,
    holder: u32,
    which: Trait,
    of: Struct,
    as_derived: bool,
}

fn judged(view: &View, item: u32, local: &[&str]) -> Option<Judged> {
    let which = standard(view, view.field(item, "trait")?, local)?;
    let type_node = view
        .field(item, "type")
        .filter(|node| view.kind(*node) == "type_identifier")?;
    let plain = view.field(item, "type_parameters").is_none() && child_of_kind(view, item, "where_clause").is_none();
    if !plain || !only_attributes(view, item, IMPL_PLAIN) || in_test(view, item) {
        return None;
    }
    let holder = view.parent(item)?;
    let of = target(view, holder, view.text(type_node))?;
    let as_derived = view
        .field(item, "body")
        .is_some_and(|list| body::matches(view, list, which, &of));
    Some(Judged {
        item,
        holder,
        which,
        of,
        as_derived,
    })
}

/// Whether the file shows the struct to have the trait, written by `derive` or exactly as `derive` would.
fn shown(all: &[Judged], one: &Judged, wanted: Trait, derived: bool) -> bool {
    derived
        || all
            .iter()
            .any(|other| same(one, other) && other.which == wanted && other.as_derived)
}

fn same(one: &Judged, other: &Judged) -> bool {
    one.holder == other.holder && one.of.name == other.of.name
}

/// Whether deriving is safe beside the other impls. `Hash` needs an equality that is the derived one, or clippy's
/// `derived_hash_with_manual_eq` rejects the result; `Copy` needs a derived `Clone`; and the `Clone` of a `Copy` type
/// is already answered by clippy's `expl_impl_clone_on_copy`.
fn stands_alone(all: &[Judged], one: &Judged) -> bool {
    match one.which {
        Trait::Hash => shown(all, one, Trait::PartialEq, one.of.derives_eq),
        Trait::Copy => shown(all, one, Trait::Clone, one.of.derives_clone),
        Trait::Clone => !one.of.derives_copy && !all.iter().any(|other| same(one, other) && other.which == Trait::Copy),
        Trait::PartialEq => true,
    }
}

impl crate::engine::FileRule for HandwrittenDerive {
    fn id(&self) -> &'static str {
        ID
    }
    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        let view = View::of(file);
        let named = |node: u32| view.field(node, "name").map(|name| view.text(name));
        let local: Vec<&str> = view
            .all()
            .filter(|node| view.kind(*node) == "trait_item")
            .filter_map(named)
            .collect();
        let impls = view.all().filter(|node| view.kind(*node) == "impl_item");
        let all: Vec<Judged> = impls.filter_map(|item| judged(&view, item, &local)).collect();
        for one in all.iter().filter(|one| one.as_derived && stands_alone(&all, one)) {
            let (name, derived) = (one.which.name(), &one.of.name);
            let gain = match one.which {
                Trait::PartialEq | Trait::Hash => "so a field added later is not left out",
                Trait::Clone | Trait::Copy => "so there is no impl to keep in step with the struct",
            };
            let message =
                format!("This `impl {name} for {derived}` does what `#[derive({name})]` does: derive it, {gain}.");
            report(&view, one.item, ID, message, out);
        }
    }
}
