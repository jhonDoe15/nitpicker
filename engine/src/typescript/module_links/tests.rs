use super::graph::{Graph, Link, Module, Named, Reference, is_covered};
use super::scan::Asked;
use crate::typescript::structure::reuse::modules::{EVERYTHING, NAMED_EXPORTS};
use std::collections::{BTreeMap, HashMap};

fn passed(exported: &str, imported: &str, source: &str) -> Link {
    Link {
        named: Some(Named {
            exported: exported.to_string(),
            imported: imported.to_string(),
            namespace: false,
            via_import: false,
        }),
        source: source.to_string(),
    }
}

fn star(source: &str) -> Link {
    Link {
        named: None,
        source: source.to_string(),
    }
}

fn modules(listed: Vec<(&'static str, Vec<Link>)>) -> HashMap<&'static str, Module> {
    listed
        .into_iter()
        .map(|(file, edges)| {
            let module = Module {
                edges,
                references: Vec::new(),
            };
            (file, module)
        })
        .collect()
}

fn used(listed: &HashMap<&'static str, Module>, source: &str, imported: &str) -> Vec<(String, String)> {
    let none = Module::default();
    let graph = Graph {
        module_of: |file: &str| listed.get(file).unwrap_or(&none),
    };
    let reference = Reference {
        source: source.to_string(),
        imported: imported.to_string(),
        members: None,
    };
    let mut found: Vec<_> = graph.used_by([&reference]).into_iter().collect();
    found.sort();
    found
}

fn pair(file: &str, name: &str) -> (String, String) {
    (file.to_string(), name.to_string())
}

#[test]
fn a_name_is_followed_to_the_file_that_declares_it() {
    let listed = modules(vec![("index", vec![passed("shown", "kept", "part"), star("rest")])]);
    assert_eq!(used(&listed, "index", "shown"), [pair("part", "kept")]);
    assert_eq!(
        used(&listed, "index", "other"),
        [pair("index", "other"), pair("rest", "other")]
    );
}

#[test]
fn a_default_export_does_not_come_through_a_star() {
    let listed = modules(vec![("index", vec![star("rest")])]);
    assert!(used(&listed, "index", "default").contains(&pair("index", "default")));
    assert!(!used(&listed, "index", NAMED_EXPORTS).contains(&pair("rest", "default")));
}

#[test]
fn a_cycle_of_stars_ends() {
    let listed = modules(vec![("one", vec![star("two")]), ("two", vec![star("one")])]);
    let found = used(&listed, "one", "name");
    assert_eq!(found, [pair("one", "name"), pair("two", "name")]);
}

#[test]
fn everything_covers_each_name_and_named_exports_all_but_the_default() {
    let everything = [pair("a", EVERYTHING)].into_iter().collect();
    let named = [pair("a", NAMED_EXPORTS)].into_iter().collect();
    assert!(is_covered(&everything, "a", "default"));
    assert!(is_covered(&named, "a", "name"));
    assert!(!is_covered(&named, "a", "default"));
    assert!(!is_covered(&named, "b", "name"));
}

#[test]
fn a_scan_keeps_the_chains_whose_end_a_support_file_uses() {
    let plain = |edges, references| Module { edges, references };
    let test = Reference {
        source: "index".to_string(),
        imported: "shown".to_string(),
        members: None,
    };
    let edges = vec![passed("shown", "kept", "part"), passed("idle", "idle", "part")];
    let listed = BTreeMap::from([
        ("index", plain(edges, Vec::new())),
        ("test", plain(Vec::new(), vec![test])),
    ]);
    let asked = Asked {
        entries: vec!["index".to_string()],
        support: vec!["test".to_string()],
        public: Vec::new(),
        production: Vec::new(),
    };
    let found = asked.answer(&listed);
    let ends: Vec<_> = found
        .chains
        .iter()
        .map(|chain| (chain.file.as_str(), chain.name.as_str()))
        .collect();
    assert_eq!(ends, [("part", "kept")]);
    assert_eq!(found.tested.into_iter().collect::<Vec<_>>(), [pair("part", "kept")]);
}
