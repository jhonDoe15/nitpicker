use super::merge::ReplacingCollectionMerge;
use super::worklist::ShrinkingWorklistJoin;
use crate::rust::rules::{lines, messages, places};

const MERGES: &str = r#"
use std::collections::{BTreeMap, HashMap, HashSet};
struct Index { callers: HashMap<String, Vec<String>> }
fn merge(mut into: HashMap<String, Vec<u32>>, from: HashMap<String, Vec<u32>>, flat: HashMap<String, u32>, mut more: HashMap<String, u32>) {
    into.extend(from.clone());
    more.extend(flat);
    for (key, values) in from {
        into.insert(key, values);
    }
    for (key, values) in from {
        if into.contains_key(&key) { continue; }
        into.insert(key, values);
    }
    for (key, values) in from {
        into.entry(key).or_default().extend(values);
    }
    let mut sets: BTreeMap<u32, HashSet<u32>> = BTreeMap::new();
    other.iter().for_each(|(key, values)| { sets.insert(*key, values); });
}
impl Index {
    fn add(&mut self, other: Index) {
        self.callers.extend(other.callers);
    }
}
"#;

#[test]
fn merges_that_replace_collections_are_reported() {
    assert_eq!(lines(&ReplacingCollectionMerge, "src/a.rs", MERGES), [5, 8, 18, 22]);
    assert!(messages(&ReplacingCollectionMerge, MERGES)[1].contains("into.entry(key).or_default().extend(values)"));
}

const LOOPED_FILLS: &str = r#"
use std::collections::HashMap;
fn every_pass_adds(units: &[Unit]) {
    let mut inner: HashMap<usize, Vec<String>> = HashMap::new();
    for unit in units {
        inner.extend(unit.by_id());
    }
    let mut other: HashMap<usize, Vec<String>> = HashMap::default();
    units.iter().for_each(|unit| other.extend(unit.by_id()));
}
fn a_new_map_each_pass(units: &[Unit]) {
    for unit in units {
        let mut own: HashMap<usize, Vec<String>> = HashMap::new();
        own.extend(unit.by_id());
    }
}
fn at_most_once_or_emptied_each_pass(units: &[Unit], out: &mut Vec<HashMap<usize, Vec<String>>>) {
    let mut first: HashMap<usize, Vec<String>> = HashMap::new();
    for unit in units {
        if unit.wanted() {
            first.extend(unit.by_id());
            break;
        }
    }
    let mut moved: HashMap<usize, Vec<String>> = HashMap::new();
    for unit in units {
        moved.extend(unit.by_id());
        out.push(std::mem::take(&mut moved));
    }
    let mut renewed: HashMap<usize, Vec<String>> = HashMap::new();
    for unit in units {
        renewed = HashMap::new();
        renewed.extend(unit.by_id());
    }
}
"#;

#[test]
fn an_extend_that_a_loop_repeats_on_one_map_is_reported() {
    assert_eq!(lines(&ReplacingCollectionMerge, "src/a.rs", LOOPED_FILLS), [6, 9]);
}

const WORKLISTS: &str = r#"
fn flow(graph: &Graph, start: usize) {
    let mut work = vec![start];
    let mut state: Vec<Facts> = vec![Facts::default(); graph.len()];
    while let Some(node) = work.pop() {
        let out = transfer(node, &state[node]);
        for next in graph.successors(node) {
            if state[next] != out {
                state[next] = out.clone();
                work.push(next);
            }
        }
    }
    while let Some(node) = work.pop() {
        let mut out = state[node].clone();
        out.retain(|fact| !conflicts(fact, &out));
        for next in graph.successors(node) {
            if state[next].join(&out) {
                work.push(next);
            }
        }
    }
    while let Some(node) = work.pop() {
        let mut out = state[node].clone();
        out.remove(&graph.killed(node));
        for next in graph.successors(node) {
            if state[next].join(&out) {
                work.push(next);
            }
        }
    }
    let mut dist = vec![u64::MAX; graph.len()];
    while let Some((node, d)) = queue.pop_front() {
        for (next, w) in graph.edges(node) {
            if d + w < dist[next] {
                dist[next] = d + w;
                queue.push_back((next, d + w));
            }
        }
    }
    while let Some(node) = work.pop() {
        let input = graph.preds(node).fold(Facts::default(), |all, pred| all.join(&state[pred]));
        if state[node] != input {
            state[node] = input;
            work.extend(graph.successors(node));
        }
    }
}
"#;

#[test]
fn worklist_joins_that_can_shrink_are_reported() {
    assert_eq!(lines(&ShrinkingWorklistJoin, "src/a.rs", WORKLISTS), [9, 18]);
    let found = messages(&ShrinkingWorklistJoin, WORKLISTS);
    assert!(
        found[0].contains("replaces the stored state of a successor"),
        "{}",
        found[0]
    );
    assert!(found[1].contains("removes facts from a copy"), "{}", found[1]);
}

const VISITS: &str = r#"
fn visits(g: &Graph) {
    while let Some(n) = stack.pop() {
        for &s in &g.succ[n] {
            if !visited[s] { visited[s] = true; stack.push(s); }
        }
    }
    while let Some(n) = queue.pop_front() {
        let d = dist[n] + 1;
        for &s in &g.succ[n] {
            if dist[s] == usize::MAX { dist[s] = d; queue.push_back(s); }
            if !depth.contains_key(&s) { depth.insert(s, d); queue.push_back(s); }
            if parent.insert(s, n).is_none() { queue.push_back(s); }
        }
    }
}
fn fresh(other: HashMap<String, Vec<u32>>) -> HashMap<String, Vec<u32>> {
    let mut map: HashMap<String, Vec<u32>> = HashMap::new();
    map.extend(other);
    map
}
"#;

#[test]
fn first_visits_and_first_fills_are_left_alone() {
    assert!(lines(&ShrinkingWorklistJoin, "src/a.rs", VISITS).is_empty());
    assert!(lines(&ReplacingCollectionMerge, "src/a.rs", VISITS).is_empty());
}

const IN_MACROS: &str = r#"
fn merge(mut into: HashMap<String, Vec<u32>>, from: HashMap<String, Vec<u32>>) {
    dbg!(into.extend(from));
}
fn flow(graph: &Graph) {
    while let Some(node) = work.pop() {
        let out = transfer(node);
        for next in graph.successors(node) {
            if state.get(&next) != Some(&out) {
                trace!("{:?}", state.insert(next, out.clone()));
                work.push(next);
            }
        }
    }
}
"#;

#[test]
fn findings_inside_macro_arguments_point_at_their_place_in_the_file() {
    assert_eq!(places(&ReplacingCollectionMerge, IN_MACROS), [(3, 10)]);
    assert_eq!(places(&ShrinkingWorklistJoin, IN_MACROS), [(10, 32)]);
}

const FRESH: &str = r#"
use std::collections::HashMap;
struct Texts { words: HashMap<String, Vec<String>> }
impl Texts {
    fn tested(&mut self, wanted: &[String]) {
        let files = by_file(wanted.iter().filter(|id| !self.words.contains_key(*id)).cloned());
        let read: Vec<_> = files.iter().map(|file| read_file(file)).collect();
        for (found, sites) in read {
            self.words.extend(found);
        }
    }
    fn untested(&mut self, wanted: &[String]) {
        let files = by_file(wanted.iter().filter(|id| !id.is_empty()).cloned());
        for found in files.iter().map(|file| read_file(file)) {
            self.words.extend(found);
        }
    }
    fn held_already(&mut self, wanted: &[String]) {
        let known = wanted.iter().filter(|id| self.words.contains_key(*id));
        self.words.extend(known.map(|id| read(id)));
    }
    fn with_others(&mut self, wanted: &[String], more: Vec<String>) {
        let ids = wanted.iter().filter(|id| !self.words.contains_key(*id)).chain(&more);
        self.words.extend(ids.map(|id| read(id)));
    }
    fn of_another_map(&mut self, wanted: &[String], other: &HashMap<String, u32>) {
        let ids = wanted.iter().filter(|id| !other.contains_key(*id));
        self.words.extend(ids.map(|id| read(id)));
    }
    fn renamed(&mut self, wanted: &[String]) {
        let ids = wanted.iter().filter(|id| !self.words.contains_key(*id));
        self.words.extend(ids.map(|id| (id.to_lowercase(), read(id))));
    }
    fn paired(&mut self, wanted: &[String]) {
        let ids = wanted.iter().filter(|id| !self.words.contains_key(*id));
        self.words.extend(ids.map(|id| (id.clone(), read(id.trim()))));
    }
    fn of_a_map(&mut self, more: HashMap<String, Vec<String>>) {
        let new: Vec<_> = more.into_iter().filter(|(id, _)| !self.words.contains_key(id)).map(|(id, texts)| (id, texts)).collect();
        self.words.extend(new);
    }
    fn of_pairs(&mut self, pairs: Vec<(String, Vec<String>)>) {
        self.words.extend(pairs.into_iter().filter(|(id, _)| !self.words.contains_key(id)));
    }
    fn another_key(&mut self, nodes: HashMap<String, Node>) {
        self.words.extend(nodes.into_values().filter(|node| !self.words.contains_key(&node.parent)).map(|node| (node.id, node.texts)));
    }
    fn made_key(&mut self, more: HashMap<String, Vec<String>>) {
        self.words.extend(more.into_iter().filter(|(id, _)| !self.words.contains_key(id)).map(|(id, texts)| (normal(&id), texts)));
    }
}
"#;

#[test]
fn entries_made_only_for_keys_the_map_does_not_hold_replace_nothing() {
    assert_eq!(
        lines(&ReplacingCollectionMerge, "src/a.rs", FRESH),
        [15, 20, 24, 28, 32, 43, 46, 49]
    );
}
