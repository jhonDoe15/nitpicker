use super::sources::{Index, Sources};
use crate::engine::source::{named_children, walk};
use std::collections::BTreeSet;
use tree_sitter::{Node, Parser};

fn sources() -> (Sources, String) {
    let java = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/java");
    let table = std::fs::read_to_string(java.join("errorprone/mod.rs")).expect("the table");
    (Sources::read(&java), table)
}

fn entries(table: &str, index: &Index) -> Vec<(String, BTreeSet<String>)> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_rust::LANGUAGE.into())
        .expect("the Rust grammar");
    let tree = parser.parse(table, None).expect("a tree");
    let text = |node: Node| table[node.byte_range()].to_string();
    let mut found = Vec::new();
    walk(tree.root_node(), |node| {
        let name = node.child_by_field_name("name").map(text);
        if node.kind() != "const_item" || name.as_deref() != Some("CHECKS") {
            return;
        }
        let list = node
            .child_by_field_name("value")
            .and_then(|value| value.child_by_field_name("value"))
            .expect("a list");
        for entry in named_children(list)
            .into_iter()
            .filter(|entry| !entry.kind().ends_with("comment"))
        {
            let parts = named_children(entry);
            let [_, path, kinds] = parts.as_slice() else {
                panic!("names, check, kinds: {}", text(entry))
            };
            let read = match kinds.kind() {
                "identifier" if text(*kinds) == "ANY" => BTreeSet::new(),
                "identifier" => index.constant(&text(*kinds)).expect("a constant of kinds"),
                _ => text(*kinds).split('"').skip(1).step_by(2).map(str::to_string).collect(),
            };
            found.push((text(*path), read));
        }
    });
    found
}

#[test]
fn every_check_returns_at_once_on_the_kinds_it_does_not_list() {
    let (sources, table) = sources();
    let index = sources.index();
    let mut wrong = Vec::new();
    let entries = entries(&table, &index);
    for (path, listed) in &entries {
        let reached = index.acts(path.rsplit("::").next().expect("a name"));
        let covered = listed.is_empty() || reached.as_ref().is_some_and(|reached| reached.is_subset(listed));
        if !covered {
            wrong.push(format!("{path}: lists {listed:?}, its source allows {reached:?}"));
        }
    }
    assert!(entries.len() > 500, "{} entries read", entries.len());
    assert!(
        wrong.is_empty(),
        "list the kinds the guard lets through, or ANY:\n{}",
        wrong.join("\n")
    );
}

#[test]
#[ignore = "writes the kinds of every entry, for filling in the table"]
fn print_the_kinds_of_every_check() {
    let (sources, table) = sources();
    let index = sources.index();
    for (path, _) in entries(&table, &index) {
        let reached = index.acts(path.rsplit("::").next().expect("a name"));
        println!(
            "KINDS\t{path}\t{}",
            reached.map_or("ANY".to_string(), |kinds| kinds
                .into_iter()
                .collect::<Vec<_>>()
                .join(","))
        );
    }
}
