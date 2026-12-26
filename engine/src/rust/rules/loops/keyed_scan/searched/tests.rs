use crate::rust::rules::loops::keyed_scan::RepeatedKeyedScan;
use crate::rust::rules::per_item::tests::run;

const NODE: &str = "
pub struct Node { name: String, alive: bool, team: u64, id: u64, children: Vec<Node>, at: Cursor }
pub struct Cursor { up: Option<Box<Node>> }
impl Node {
    pub fn child(&self, name: &str) -> Option<&Node> { self.children.iter().find(|one| one.name == name) }
    pub fn grow(&mut self) { self.children = load(); }
    pub fn show(&mut self) { self.name.push('a'); }
}
fn child<'a>(all: &'a [Node], name: &str) -> Option<&'a Node> { all.iter().find(|one| one.name == name) }
fn alive(all: &[Node], id: u64) -> bool { all.iter().any(|one| one.alive && one.id == id) }
fn within(all: &[Node], team: u64, id: u64) -> bool { all.iter().any(|one| one.team == team && one.id == id) }
fn whole(all: &[Node], id: u64) -> bool { all.iter().any(|one| one.same(id) && one.id == id) }
fn four(all: &[Node; 4], id: u64) -> bool { all.iter().any(|one| one.id == id) }
fn five(all: &ArrayVec<Node, 5>, id: u64) -> bool { all.iter().any(|one| one.id == id) }
fn hashes(all: &[[u8; 4]], id: u8) -> bool { all.iter().any(|one| one.first() == id) }
fn equal(all: &[Node], id: u64) -> bool { all.iter().all(|one| one.id == id) }
fn known(all: &[Node], by: &Map, id: u64) -> Option<&Node> {
    if let Some(found) = by.get(&id) { return Some(found); }
    all.iter().find(|one| one.id == id)
}
fn matched(all: &[Node], by: &Map, id: u64) -> Option<&Node> {
    match by.get(&id) { Some(found) => Some(found), None => all.iter().find(|one| one.id == id) }
}
fn otherwise(all: &[Node], by: &Map, id: u64) -> Option<&Node> {
    let Some(found) = by.get(&id) else { return all.iter().find(|one| one.id == id); };
    Some(found)
}
fn elsewhere(all: &[Node], by: &Map, id: u64) -> Option<&Node> {
    if by.get(&id).is_some_and(|one| one.off) { return None; }
    if by.contains_key(&id) { None } else { all.iter().find(|one| one.id == id) }
}
fn counted(all: &[Node], by: &Map, id: u64) -> Option<&Node> {
    if let Some(limit) = by.get(\"limit\") { return None; }
    all.iter().find(|one| one.id == id)
}
";

fn reported(name: &str, looped: &str) -> bool {
    let text = format!("{NODE}{looped}\n");
    let found = run(&RepeatedKeyedScan::default(), name, "", &[("src/lib.rs", &text)]);
    !found.is_empty()
}

fn judged(group: &str, expected: bool, forms: &[&str]) {
    for (at, form) in forms.iter().enumerate() {
        assert_eq!(reported(&format!("{group}-{at}"), form), expected, "{form}");
    }
}

#[test]
fn a_walk_down_a_path_is_left() {
    let forms = [
        "fn f(root: &Node, path: &[&str]) { let mut node = root; for p in path { node = node.child(p).unwrap(); } }",
        "fn f(root: &Node, path: &[&str]) { let mut node = root; for p in path {
            if let Some(next) = node.child(p) { node = next; } } }",
        "fn f(root: &Node, path: &[&str]) { let mut node = root; for p in path {
            match node.child(p) { Some(next) => node = next, None => break } } }",
        "fn f(root: &Node, path: &[&str]) { let mut node = root; for p in path {
            let next = node.child(p).unwrap(); (node, _) = (next, 1); } }",
        "fn f(root: &Node, path: &[&str]) { let mut node = root; for p in path {
            node = child(&node.children, p).unwrap(); } }",
        "fn f(mut at: &Node, path: &[&str]) { for p in path { child(&at.children, p); at = at.up(); } }",
        "pub struct Walk { at: Node }\nimpl Walk { fn f(&mut self, path: &[&str]) { for p in path {
            self.at = self.at.child(p).unwrap().clone(); } } }",
    ];
    judged("scan-path", false, &forms);
}

#[test]
fn a_value_that_only_the_outer_loop_replaces_is_reported() {
    let forms = [
        "fn f(all: &[Node], mut node: &Node, names: &[&str]) { for one in all { node = one;
            for name in names { send(node.child(name)); } } }",
        "fn f(node: &Node, names: &[&str]) { let mut last = None; for name in names { last = node.child(name); } }",
    ];
    judged("scan-outer", true, &forms);
}

#[test]
fn a_list_whose_tested_field_changes_in_the_loop_is_left() {
    let forms = [
        "fn f(all: &mut [Node], ids: &[u64]) { for id in ids { if alive(all, *id) { all[0].alive = false; } } }",
        "fn f(all: &mut [Node], ids: &[u64]) { for id in ids { if alive(all, *id) {
            for one in all.iter_mut() { one.alive = false; } } } }",
        "fn f(all: &mut [Node], ids: &[u64]) { for id in ids { if alive(all, *id) {
            all.iter_mut().for_each(|one| one.id += 1); } } }",
        "fn f(all: &mut [Node], ids: &[u64]) { for id in ids { if alive(all, *id) {
            let one = &mut all[0]; one.alive = false; } } }",
        "fn f(all: &mut [Node], ids: &[u64]) { for id in ids { if whole(all, *id) { all[0].name = next(); } } }",
        "pub struct All { all: Vec<Node> }\nimpl All { fn f(&mut self, ids: &[u64]) { for id in ids {
            if alive(&self.all, *id) { self.all[0].alive = false; } } } }",
    ];
    judged("scan-field", false, &forms);
}

#[test]
fn a_change_to_a_field_that_the_search_does_not_read_is_reported() {
    let form = "fn f(all: &mut [Node], ids: &[u64]) { for id in ids { if alive(all, *id) { all[0].name = next(); } } }";
    judged("scan-other-field", true, &[form]);
}

#[test]
fn a_list_that_a_called_method_changes_is_left() {
    let looped = "fn f(node: &mut Node, names: &[&str]) { for name in names { send(node.child(name)); node.grow(); } }";
    judged("scan-grow", false, &[looped]);
    judged("scan-show", true, &[&looped.replace("grow", "show")]);
    let other = "pub struct Other { children: Vec<u8> }
        impl Other { pub fn grow(&mut self) { self.children = load(); } }
        fn f(node: &Node, other: &mut Other, names: &[&str]) {
            for name in names { send(node.child(name)); other.grow(); } }";
    judged("scan-grow-other", true, &[other]);
    let grown = "pub struct Seen { ids: Vec<u64> }
        impl Seen {
            fn has(&self, id: u64) -> bool { self.ids.iter().any(|one| one.key() == id) }
            fn put(&mut self, id: u64) { self.ids.push(id); }
            fn f(&mut self, ids: &[u64]) { for id in ids { if !self.has(*id) { self.put(*id); } } }
        }";
    judged("scan-grown", true, &[grown]);
    judged("scan-emptied", false, &[&grown.replace("push(id)", "clear()")]);
    let given = "pub struct All { all: Vec<Node> }\nimpl All { fn put(&mut self, id: u64) { self.all.push(of(id)); }
        fn f(&mut self, ids: &[u64]) { for id in ids { if !alive(&self.all, *id) { self.put(*id); } } } }";
    judged("scan-put", false, &[given]);
    judged(
        "scan-put-other",
        true,
        &[&given.replace("self.all.push", "self.log.push")],
    );
}

#[test]
fn a_search_after_a_missed_lookup_is_left() {
    let looped = "fn f(all: &[Node], by: &Map, ids: &[u64]) { for id in ids { send(known(all, by, *id)); } }";
    let forms = ["known", "matched", "otherwise"].map(|name| looped.replace("known", name));
    judged("scan-missed", false, &forms.each_ref().map(String::as_str));
    let forms = ["counted", "elsewhere"].map(|name| looped.replace("known", name));
    judged("scan-limit", true, &forms.each_ref().map(String::as_str));
}

#[test]
fn every_key_of_a_search_counts() {
    let looped = "fn f(all: &[Node], team: u64, ids: &[u64]) { for id in ids { send(within(all, team, *id)); } }";
    judged("scan-keys", true, &[looped, &looped.replace("team, *id", "*id, team")]);
}

#[test]
fn short_arrays_and_a_test_that_all_are_equal_are_left() {
    let looped = "fn f(all: &[Node; 4], ids: &[u64]) { for id in ids { send(four(all, *id)); } }";
    let forms = ["four", "five", "equal"].map(|name| looped.replace("four", name));
    judged("scan-short", false, &forms.each_ref().map(String::as_str));
    judged("scan-hashes", true, &[&looped.replace("four", "hashes")]);
    let direct = "fn f(all: &[Node], ids: &[u64]) { for id in ids { send(all.iter().all(|one| one.id == *id)); } }";
    judged("scan-equal", false, &[direct]);
    judged(
        "scan-none",
        true,
        &[&direct.replace("one.id == *id", "!(one.id == *id)")],
    );
}
