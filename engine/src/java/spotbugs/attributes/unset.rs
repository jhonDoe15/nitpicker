//! Fields the run loads and never gives a value (UnreadFields), measured on test code:
//! - UWF_UNWRITTEN_FIELD, UWF_UNWRITTEN_PUBLIC_OR_PROTECTED_FIELD: nothing stores into the field. Priority 2, one
//!   less for a primitive, for a field of an enum and for a class whose `Class` object the run names, which `-medium`
//!   hides. A field with an annotation its class file keeps on it is skipped.
//! - UWF_NULL_FIELD: every store is a written `null`, not one from a local, a call, a cast or a choice. Priority 1
//!   when NP_UNWRITTEN_FIELD finds it dereferenced, else 2. One less for a class named as above, an enum, a class
//!   that is abstract, twice when only abstract classes load the field, and a serializable class when nothing
//!   dereferences the field; a static or annotated field is
//!   priority 3 or lower.
//! - NP_UNWRITTEN_FIELD, NP_UNWRITTEN_PUBLIC_OR_PROTECTED_FIELD: see `unset_reads`.
//!
//! None of them for a field whose name starts with `_`, in a class that declares a native method, in a class with
//! five or more such fields, or where nine classes of the run have such a field of the same name, which SpotBugs takes
//! to be filled in another way; nor for a field with a name of one letter in a class with three or more. The finding on
//! the field sits on the first load or store SpotBugs meets.
use super::Write;
use super::settle::Key;
use super::unread::kept;
use crate::engine::finding::Finding;
use crate::java::types::index::TypeIndex;
use crate::java::types::model::{ClassInfo, Field, Type, flag};
use std::collections::{HashMap, HashSet};

pub const UNWRITTEN: &str = "UWF_UNWRITTEN_FIELD";
pub const UNWRITTEN_OPEN: &str = "UWF_UNWRITTEN_PUBLIC_OR_PROTECTED_FIELD";
pub const NULL: &str = "UWF_NULL_FIELD";

/// How many unset fields of one class make SpotBugs report none of them.
const TOO_MANY: usize = 5;

/// How many unset fields of one class make SpotBugs leave out those with a name of one letter.
const FEW_LETTERS: usize = 3;

/// How many methods may dereference an unset field before SpotBugs takes it to be filled in another way.
const MOST_READERS: usize = 6;

/// How many classes of the run with an unset field of one name make SpotBugs report none of them.
const TOO_COMMON: usize = 9;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Unset {
    Never,
    OnlyNull,
}

/// Whether the class file keeps an annotation on the field: not one of source retention, nor one that only marks
/// types.
fn annotated(index: &TypeIndex, declared: &Field) -> bool {
    let types =
        crate::java::types::model::target::bit("TYPE_USE") | crate::java::types::model::target::bit("TYPE_PARAMETER");
    declared
        .annotations
        .iter()
        .filter(|name| kept(index, name))
        .any(|name| {
            index
                .get(name)
                .and_then(|info| info.targets)
                .is_none_or(|targets| targets & !types != 0)
        })
}

/// Whether nothing gives the field a value, for a field SpotBugs looks at.
pub fn unset(index: &TypeIndex, declared: &Field, accesses: &[Write]) -> Option<Unset> {
    let loaded = accesses.iter().any(|access| !access.store && !access.copy);
    let given = accesses.iter().any(|access| access.gives() && !access.null);
    if !loaded || given {
        return None;
    }
    if accesses.iter().any(|access| access.store && access.null) {
        return Some(Unset::OnlyNull);
    }
    (declared.flags & flag::FINAL == 0 && !annotated(index, declared)).then_some(Unset::Never)
}

/// Leaves out the fields SpotBugs takes to be filled in another way.
pub fn few(index: &TypeIndex, mut found: HashMap<Key, Unset>) -> HashMap<Key, Unset> {
    found.retain(|(_, name), _| !name.starts_with('_'));
    let mut classes: HashMap<String, usize> = HashMap::new();
    let mut names: HashMap<String, usize> = HashMap::new();
    for (class, name) in found.keys() {
        *classes.entry(class.clone()).or_default() += 1;
        *names.entry(name.clone()).or_default() += 1;
    }
    found.retain(|(class, name), _| {
        let short = name.chars().count() == 1;
        classes[class] < if short { FEW_LETTERS } else { TOO_MANY }
            && names[name] < TOO_COMMON
            && !index.get(class).is_some_and(super::unread::native)
    });
    found
}

/// The pattern and priority of an unset field that `-medium` shows.
pub fn shown(
    index: &TypeIndex,
    literals: &HashSet<String>,
    info: &ClassInfo,
    declared: &Field,
    unset: Unset,
    readers: usize,
    accesses: &[Write],
) -> Option<(&'static str, u8)> {
    let is = |bit: u32| declared.flags & bit != 0;
    let named = literals.contains(&info.name) || info.flags & flag::ENUM != 0;
    if unset == Unset::Never {
        let rule = if is(flag::PUBLIC | flag::PROTECTED) {
            UNWRITTEN_OPEN
        } else {
            UNWRITTEN
        };
        return (!named && !matches!(declared.kind, Type::Primitive(_))).then_some((rule, 2));
    }
    let serializable = readers == 0 && index.is_subtype_seen(&info.name, "java.io.Serializable");
    let deprecated = declared.annotations.iter().any(|name| name == "java.lang.Deprecated");
    let is_abstract = |class: &ClassInfo| class.flags & flag::ABSTRACT != 0;
    let held = || {
        let mut loads = accesses.iter().filter(|access| !access.store);
        loads.all(|load| index.get(&load.by).is_some_and(is_abstract))
    };
    let level = if (1..=MOST_READERS).contains(&readers) { 1 } else { 2 }
        + u8::from(named)
        + u8::from(is_abstract(info))
        + u8::from(is_abstract(info) && held())
        + u8::from(serializable)
        + u8::from(is(flag::FINAL) && readers == 0)
        + u8::from(annotated(index, declared))
        + u8::from(deprecated);
    (level < 3 && !is(flag::STATIC)).then_some((NULL, level))
}

/// The dereferences of an unset field that `-medium` shows: those of an annotated field or of a field of an abstract
/// class are priority 3.
pub fn reported(index: &TypeIndex, info: &ClassInfo, declared: &Field, found: Vec<Option<Finding>>) -> Vec<Finding> {
    let hidden = found.len() > MOST_READERS || info.flags & flag::ABSTRACT != 0 || annotated(index, declared);
    if hidden {
        Vec::new()
    } else {
        found.into_iter().flatten().collect()
    }
}

pub fn message(rule: &str, name: &str) -> String {
    match rule {
        NULL => format!("Field only ever set to null: {name}"),
        UNWRITTEN_OPEN => format!("Unwritten public or protected field: {name}"),
        _ => format!("Unwritten field: {name}"),
    }
}
