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
        interfaces: interfaces.iter().map(ToString::to_string).collect(),
        ..ClassInfo::default()
    }
}

#[test]
fn without_a_view_everything_is_visible() {
    let index = loaded(None);
    assert!(index.seen(LIB_CLASS));
    assert_eq!(
        index.get_seen(LIB_CLASS).map(|found| found.name.as_str()),
        Some(LIB_CLASS)
    );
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
    index.set_view(std::slice::from_ref(&other));
    index.load_binaries(&[other]);
    assert_eq!(index.binary_classes(), 0);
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
    assert_eq!(
        index.lineage("p.Sub").as_slice(),
        ["p.Sub", "p.Mid", "p.Root", "java.lang.Cloneable", "java.lang.Object"]
    );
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

fn fixture(case: &str, entry: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/spotbugs-visible")
        .join(case)
        .join(entry)
}

/// SpotBugs loads a name from any visible entry, so a hidden earlier entry does not hide a later visible duplicate.
#[test]
fn a_name_declared_by_a_later_visible_entry_is_seen() {
    let (hidden, visible) = (fixture("duplicate", "shadow"), fixture("duplicate", "lib"));
    let mut index = TypeIndex::default();
    index.set_view(std::slice::from_ref(&visible));
    index.load_binaries(&[hidden.clone(), visible.clone()]);
    assert!(index.seen("p.Box"));
    // The visible declaration is the one read: it has `getX`, the hidden one does not.
    assert!(
        index
            .get_seen("p.Box")
            .is_some_and(|found| found.methods.iter().any(|method| method.name == "getX"))
    );
    let mut reversed = TypeIndex::default();
    reversed.set_view(std::slice::from_ref(&visible));
    reversed.load_binaries(&[visible, hidden]);
    assert!(reversed.seen("p.Box"));
}

#[test]
fn a_name_declared_only_by_hidden_entries_stays_hidden() {
    let (hidden, other) = (fixture("duplicate", "shadow"), fixture("duplicate", "lib"));
    let mut index = TypeIndex::default();
    index.set_view(&[]);
    index.load_binaries(&[hidden, other]);
    assert!(!index.seen("p.Box"));
}

/// A hidden jar that re-ships a JDK class does not hide it: SpotBugs reads the JDK's own.
#[test]
fn a_jdk_name_shadowed_by_a_hidden_entry_is_seen() {
    let mut index = TypeIndex::default();
    index.set_view(&[]);
    index.load_binaries(&[fixture("jdk", "shadow")]);
    assert!(!index.seen("org.w3c.dom.Document"));
    index.load_jdk(&[fixture("jdk", "shadow")]);
    assert!(index.seen("org.w3c.dom.Document"));
    assert!(
        index
            .get_seen("org.w3c.dom.Document")
            .is_some_and(|found| found.name == "org.w3c.dom.Document")
    );
}

#[test]
fn the_class_path_wins_over_the_jdk_and_each_name_is_listed_once() {
    let outer = std::collections::HashSet::from(["shop.Base".to_string()]);
    let nested = |jdk: &[PathBuf]| {
        let mut index = loaded(None);
        index.load_jdk(jdk);
        let mut nested = index.nested_in(&outer);
        nested.sort();
        (nested, index)
    };
    let (alone, _) = nested(&[]);
    let (twice, _) = nested(&[lib()]);
    assert_eq!(alone, twice);
    let signatures = PathBuf::from(std::env::var("JAVA_HOME").expect("a JDK"))
        .join("lib")
        .join("ct.sym");
    let mut index = TypeIndex::default();
    index.load_binaries(&[fixture("jdk", "shadow")]);
    assert!(index.load_release(&signatures, 17));
    assert!(
        index
            .get("org.w3c.dom.Document")
            .is_some_and(|found| found.methods.is_empty())
    );
    assert!(index.has("java.lang.String"));
}

#[test]
fn several_jdk_entries_are_looked_up_like_one() {
    for order in [[fixture("jdk", "shadow"), lib()], [lib(), fixture("jdk", "shadow")]] {
        let mut index = TypeIndex::default();
        index.load_jdk(&order);
        assert!(index.has("org.w3c.dom.Document") && index.has(LIB_CLASS));
        assert!(index.get(LIB_CLASS).is_some_and(|found| found.name == LIB_CLASS));
    }
}

#[test]
fn an_older_release_of_a_jdk_name_shadowed_by_a_hidden_entry_is_seen() {
    let signatures = PathBuf::from(std::env::var("JAVA_HOME").expect("a JDK"))
        .join("lib")
        .join("ct.sym");
    let mut index = TypeIndex::default();
    index.set_view(&[]);
    index.load_binaries(&[fixture("jdk", "shadow")]);
    assert!(!index.seen("org.w3c.dom.Document"));
    assert!(index.load_release(&signatures, 17));
    assert!(index.seen("org.w3c.dom.Document"));
    // The release's declaration replaced the hidden entry's empty one: it has setters.
    assert!(
        index
            .get_seen("org.w3c.dom.Document")
            .is_some_and(|found| found.methods.iter().any(|method| method.name == "setXmlStandalone"))
    );
}

/// Module-path entries are not class path entries: the flag never names them, so they stay visible.
#[test]
fn a_module_path_entry_stays_visible_when_the_flag_lists_other_entries() {
    let module = fixture("modules", "module");
    let options = crate::java::settings::Settings {
        module_path: vec![module],
        spotbugs_classpath: Some(Vec::new()),
        ..Default::default()
    }
    .options();
    let project = super::project::build(&[], &options);
    assert!(project.index.seen("q.Mod"));
}

#[test]
fn superclasses_seen_ends_at_a_hidden_superclass() {
    let index = chain();
    assert_eq!(index.superclasses_seen("p.Sub"), ["p.Sub", "p.Mid"]);
    assert_eq!(index.superclasses("p.Sub"), ["p.Sub", "p.Mid", "p.Root"]);
}

#[test]
fn touches_hidden_is_true_over_a_hidden_ancestor_and_for_a_hidden_class() {
    let index = chain();
    assert!(index.touches_hidden("p.Sub"));
    assert!(index.touches_hidden("p.Mid"));
    assert!(!index.touches_hidden("p.Root"));
}

#[test]
fn touches_hidden_is_false_without_a_view() {
    let mut index = TypeIndex::default();
    index.put(class("p.Sub", Some("p.Mid"), &[]));
    index.put(class("p.Mid", None, &[]));
    assert!(!index.touches_hidden("p.Sub"));
}
