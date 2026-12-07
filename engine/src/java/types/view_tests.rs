//! The SpotBugs view of the index: classes whose entry is outside `--spotbugs-classpath` are hidden.
use super::index::TypeIndex;
use super::model::ClassInfo;
use std::path::PathBuf;

const LIB_CLASS: &str = "shop.Base";

fn lib() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/errorprone-lombok-modelled-classes")
}

fn loaded(view: Option<&[PathBuf]>) -> TypeIndex {
    let mut index = TypeIndex::default();
    if let Some(entries) = view {
        index.set_view(entries);
    }
    index.load_binaries(&[lib()]);
    index
}

fn class(name: &str, superclass: Option<&str>, interfaces: &[&str]) -> ClassInfo {
    ClassInfo {
        name: name.to_string(),
        superclass: superclass.map(String::from),
        interfaces: interfaces.iter().map(|name| name.to_string()).collect(),
        ..ClassInfo::default()
    }
}

#[test]
fn without_a_view_everything_is_visible() {
    let index = loaded(None);
    assert!(index.seen(LIB_CLASS));
    assert_eq!(index.get_seen(LIB_CLASS).map(|found| found.name.as_str()), Some(LIB_CLASS));
}

#[test]
fn an_empty_view_hides_every_entry() {
    let index = loaded(Some(&[]));
    assert!(!index.seen(LIB_CLASS));
    assert!(index.get_seen(LIB_CLASS).is_none());
    assert_eq!(index.get(LIB_CLASS).map(|found| found.name.as_str()), Some(LIB_CLASS));
}

#[test]
fn a_listed_entry_is_visible_by_canonical_path() {
    let roundabout = lib().join("shop").join("..");
    assert!(loaded(Some(&[roundabout])).seen(LIB_CLASS));
}

#[test]
fn a_listed_entry_that_does_not_exist_matches_literally_and_others_stay_hidden() {
    let other = PathBuf::from("/no/such/entry");
    assert!(!loaded(Some(std::slice::from_ref(&other))).seen(LIB_CLASS));
    let mut index = TypeIndex::default();
    index.set_view(&[other.clone()]);
    index.load_binaries(&[other]);
    assert_eq!(index.binary_classes, 0);
}

#[test]
fn a_source_class_with_a_hidden_name_is_visible() {
    let mut index = loaded(Some(&[]));
    index.put(class(LIB_CLASS, None, &[]));
    assert!(index.seen(LIB_CLASS));
    assert!(index.get_seen(LIB_CLASS).is_some());
}

/// Source `Sub` extends hidden `Mid`, which extends `Root` and implements `Marker`; `Root` is visible.
fn chain() -> TypeIndex {
    let mut index = TypeIndex::default();
    index.set_view(&[]);
    index.put(class("p.Sub", Some("p.Mid"), &[]));
    index.put(class("p.Mid", Some("p.Root"), &["java.lang.Cloneable"]));
    index.put(class("p.Root", None, &[]));
    index.put(class("java.lang.Cloneable", None, &[]));
    index.put(class("java.lang.Object", None, &[]));
    index.hide("p.Mid");
    index.settle();
    index
}

#[test]
fn lineage_seen_lists_a_hidden_ancestor_without_expanding_it() {
    let index = chain();
    assert_eq!(index.lineage_seen("p.Sub").as_slice(), ["p.Sub", "p.Mid"]);
    assert_eq!(index.lineage("p.Sub").as_slice(), ["p.Sub", "p.Mid", "p.Root", "java.lang.Cloneable", "java.lang.Object"]);
}

#[test]
fn is_subtype_seen_stops_at_a_hidden_class() {
    let index = chain();
    assert!(index.is_subtype_seen("p.Sub", "p.Mid"));
    assert!(!index.is_subtype_seen("p.Sub", "p.Root"));
    assert!(!index.is_subtype_seen("p.Mid", "java.lang.Cloneable"));
    assert!(index.is_subtype_seen("p.Sub", "java.lang.Object"));
    assert!(index.is_subtype("p.Sub", "p.Root"));
}

#[test]
fn is_subtype_seen_needs_every_part_of_an_intersection() {
    let index = chain();
    assert!(index.is_subtype_seen("p.Sub", "p.Sub&p.Mid"));
    assert!(!index.is_subtype_seen("p.Sub", "p.Mid&p.Root"));
}

#[test]
fn complete_seen_is_false_over_a_hidden_ancestor() {
    let index = chain();
    assert!(index.complete("p.Sub"));
    assert!(!index.complete_seen("p.Sub"));
    assert!(index.complete_seen("p.Root"));
}
