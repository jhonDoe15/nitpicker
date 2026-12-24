use super::hash::HashOrderOutput;
use crate::rust::rules::lines;

const REPORTED: &str = r#"use std::collections::{HashMap, HashSet};
struct Index { by_name: HashMap<String, u32> }
impl Index {
    fn label(&self) -> String {
        self.by_name.keys().cloned().collect::<Vec<_>>().join(",")
    }
}
fn text(map: &HashMap<u32, String>) -> String {
    let mut out = String::new();
    for value in map.values() {
        out.push_str(value);
    }
    out
}
fn printed(map: HashMap<u32, u32>) {
    for (key, value) in &map {
        println!("{key} {value}");
    }
}
fn compared() {
    let mut set = HashSet::new();
    set.insert(1);
    let got: Vec<u32> = set.into_iter().collect();
    assert_eq!(got, vec![1]);
}
"#;

const SILENT: &str = r#"use std::collections::{BTreeMap, HashMap, HashSet};
use rustc_hash::FxHashMap;
fn one_file_each(map: &HashMap<String, String>) {
    for (name, body) in map {
        let mut file = create(name);
        write!(file, "{body}");
    }
}
fn every_client(clients: &mut HashMap<u32, Client>) {
    for client in clients.values_mut() {
        writeln!(client, "ping");
    }
}
fn placeholders(map: &HashMap<u32, u32>) -> String {
    map.keys().map(|_| "?").collect::<Vec<_>>().join(",")
}
fn returned_list(map: &HashMap<u32, u32>) -> Vec<u32> {
    map.keys().copied().collect()
}
fn returned_pushes(seen: &HashSet<u32>) -> Vec<u32> {
    let mut out = Vec::new();
    for id in seen {
        out.push(*id);
    }
    out
}
fn sorted(map: &HashMap<u32, u32>) -> Vec<u32> {
    let mut keys: Vec<u32> = map.keys().copied().collect();
    keys.sort_unstable();
    keys
}
fn sorted_loop(seen: &HashSet<u32>) -> Vec<u32> {
    let mut out = Vec::new();
    for id in seen {
        out.push(*id);
    }
    out.sort();
    out
}
fn summed(map: &HashMap<u32, u32>) -> u32 {
    map.values().sum()
}
fn ordered_set(map: &HashMap<u32, u32>) -> std::collections::BTreeSet<u32> {
    map.keys().copied().collect()
}
fn another_map(map: &HashMap<u32, u32>) -> HashMap<u32, u32> {
    map.iter().map(|(k, v)| (*k, *v)).collect()
}
fn btree(map: &BTreeMap<u32, u32>) -> Vec<u32> {
    map.keys().copied().collect()
}
fn fixed(map: &FxHashMap<u32, u32>) -> Vec<u32> {
    map.keys().copied().collect()
}
fn own_hasher(map: &HashMap<u32, u32, Fixed>) -> Vec<u32> {
    map.keys().copied().collect()
}
fn handed_on(map: &HashMap<u32, u32>) {
    let keys: Vec<u32> = map.keys().copied().collect();
    store(keys);
}
fn counted(map: &HashMap<u32, u32>) -> usize {
    let keys: Vec<u32> = map.keys().copied().collect();
    keys.len()
}
fn unknown(map: &Other) -> Vec<u32> {
    map.keys().copied().collect()
}
"#;

#[test]
fn hash_order_that_is_seen_is_reported() {
    assert_eq!(lines(&HashOrderOutput, "src/a.rs", REPORTED), [5, 10, 16, 23]);
}

#[test]
fn hash_order_that_is_not_seen_is_silent() {
    assert!(lines(&HashOrderOutput, "src/a.rs", SILENT).is_empty());
}
