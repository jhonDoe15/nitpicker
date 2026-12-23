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
const STRUCT_PLAIN: &[&str] = &["derive", "repr", "allow", "expect", "doc", "must_use", "serde", "non_exhaustive", "cfg", "deprecated"];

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
}

/// The standard trait an impl names, through the file's `use` lines; a trait of the same name from elsewhere is none.
fn standard(view: &View, written: u32) -> Option<Trait> {
    if !matches!(view.kind(written), "type_identifier" | "scoped_type_identifier") {
        return None;
    }
    let text = view.text(written);
    let name = text.rsplit("::").next()?;
    let found = [Trait::Clone, Trait::Copy, Trait::PartialEq, Trait::Hash].into_iter().find(|known| known.name() == name)?;
    let local = view.all().any(|node| view.kind(node) == "trait_item" && view.field(node, "name").is_some_and(|own| view.text(own) == name));
    let ours = |path: &str| {
        let path = path.trim_start_matches("::");
        path.starts_with("std::") || path.starts_with("core::")
    };
    let standard = match Serde::of(view).full(text) {
        Some(path) => ours(&path),
        None => !text.contains("::") && found != Trait::Hash,
    };
    (standard && !local).then_some(found)
}

/// The one struct with the name among the siblings of an impl, if derive could be written on it.
fn target(view: &View, holder: u32, name: &str) -> Option<Struct> {
    let mut structs = view.children(holder).iter().copied().filter(|node| view.kind(*node) == "struct_item" && view.field(*node, "name").is_some_and(|own| view.text(own) == name));
    let item = structs.next().filter(|_| structs.next().is_none())?;
    let packed = crate::rust::rules::support::attributes(view, item).iter().any(|text| text.contains("packed"));
    if view.field(item, "type_parameters").is_some() || packed || !only_attributes(view, item, STRUCT_PLAIN) {
        return None;
    }
    let mut found = Struct { name: name.to_string(), fields: Vec::new(), tuple: false, types: Vec::new(), derives_copy: Attributes::of(view, item).derives("Copy") };
    let Some(body) = view.field(item, "body") else { return Some(found) };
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

/// The trait and the struct of an impl that derive could stand for.
fn judged(view: &View, item: u32) -> Option<(Trait, Struct)> {
    let which = standard(view, view.field(item, "trait")?)?;
    let type_node = view.field(item, "type").filter(|node| view.kind(*node) == "type_identifier")?;
    let plain = view.field(item, "type_parameters").is_none() && child_of_kind(view, item, "where_clause").is_none();
    if !plain || !only_attributes(view, item, IMPL_PLAIN) || in_test(view, item) {
        return None;
    }
    let found = target(view, view.parent(item)?, view.text(type_node))?;
    Some((which, found))
}

/// Whether the impl of a trait for a struct in the same list of items is what derive writes.
fn as_derived(view: &View, item: u32, which: Trait, of: &Struct) -> bool {
    let Some(list) = view.field(item, "body") else { return false };
    body::matches(view, list, which, of)
}

/// Whether the struct has a hand-written impl of the trait that differs from the derived one.
fn differs(view: &View, impls: &[u32], wanted: Trait, of: &Struct) -> bool {
    impls.iter().any(|item| {
        judged(view, *item).is_some_and(|(which, found)| which == wanted && found.name == of.name && !as_derived(view, *item, which, &found))
    })
}

/// The hand-written impl that keeps a derive-like impl of this trait in place: `Hash` derived next to an equality of
/// its own is what clippy's `derived_hash_with_manual_eq` rejects, and `Copy` written by hand belongs beside the
/// `Clone` written by hand.
fn partner(which: Trait) -> Option<Trait> {
    match which {
        Trait::Hash => Some(Trait::PartialEq),
        Trait::Copy => Some(Trait::Clone),
        _ => None,
    }
}

/// Whether the struct is `Copy`, so that clippy's `expl_impl_clone_on_copy` already answers its `Clone`.
fn is_copy(view: &View, item: u32, impls: &[u32], of: &Struct) -> bool {
    let holder = view.parent(item);
    let written = impls.iter().any(|other| view.parent(*other) == holder && judged(view, *other).is_some_and(|(which, found)| which == Trait::Copy && found.name == of.name));
    written || of.derives_copy
}

impl crate::engine::FileRule for HandwrittenDerive {
    fn id(&self) -> &'static str {
        ID
    }
    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        let view = View::of(file);
        let impls: Vec<u32> = view.all().filter(|node| view.kind(*node) == "impl_item").collect();
        for item in &impls {
            let Some((which, of)) = judged(&view, *item) else { continue };
            let elsewhere = partner(which).is_some_and(|other| differs(&view, &impls, other, &of)) || which == Trait::Clone && is_copy(&view, *item, &impls, &of);
            if !as_derived(&view, *item, which, &of) || elsewhere {
                continue;
            }
            let (name, derived) = (which.name(), &of.name);
            let message = format!("This `impl {name} for {derived}` does what `#[derive({name})]` does: derive it, so a field added later is not left out.");
            report(&view, *item, ID, message, out);
        }
    }
}
