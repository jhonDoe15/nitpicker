//! Direct tests of the binding facts on fixtures: each fact and each shape that must not count is pinned here.
mod context;
mod hints;
mod liveness;
mod resolved;

use super::{Binding, Bindings};
use crate::engine::source::SourceFile;
use crate::rust::rules::support::View;
use std::rc::Rc;

/// A fixture as the source file `src/a.rs`.
fn file(text: &str) -> SourceFile {
    let tree = crate::engine::runner::parse_text(text, &crate::rust::Rust).expect("tree");
    let (names, lone_returns) = (Default::default(), Vec::new());
    SourceFile {
        path: "src/a.rs".into(),
        text: text.to_string(),
        tree,
        names,
        lone_returns,
        above: Default::default(),
        patterns: Default::default(),
    }
}

/// The nodes of a kind whose text starts with `text`, in document order.
fn nodes(view: &View, kind: &str, text: &str) -> Vec<u32> {
    view.all()
        .filter(|at| view.kind(*at) == kind && view.text(*at).starts_with(text))
        .collect()
}

/// The first node of a kind whose text starts with `text`.
fn node(view: &View, kind: &str, text: &str) -> u32 {
    nodes(view, kind, text).first().copied().expect(text)
}

/// The `nth` binding named `name`, counted from 0.
fn binding<'b>(facts: &'b Bindings, name: &str, nth: usize) -> &'b Binding {
    facts
        .all()
        .iter()
        .filter(|binding| binding.name == name)
        .nth(nth)
        .expect(name)
}

const SCOPES: &str = r#"
fn scopes(value: Option<u8>, limit: u8, pairs: Vec<(u8, u8)>) {
    if let Some(found) = value && found > limit { use_it(found); }
    while let Some(next) = pop() { use_it(next); }
    for (a, b) in pairs { use_it(a); }
    match value { Some(x) if x > limit => use_it(x), Point { y, .. } => use_it(y), _ => {} }
    let add = |left, right: u8| left + right;
    'label: loop { break 'label; }
}
"#;

#[test]
fn patterns_bind_their_names_and_reads_resolve_to_them() {
    let source = file(SCOPES);
    let view = View::of(&source);
    let facts = view.bindings();
    let names: Vec<&str> = facts.all().iter().map(|binding| binding.name.as_str()).collect();
    let parameters = ["value", "limit", "pairs"];
    let patterns = ["found", "next", "a", "b", "x", "y", "add", "left", "right"];
    assert_eq!(names, [&parameters[..], &patterns[..]].concat());
    let limit = binding(&facts, "limit", 0);
    let reads = nodes(&view, "identifier", "limit");
    assert_eq!(reads.len(), 3);
    for read in &reads[1..] {
        assert_eq!(facts.resolve(*read).map(|binding| binding.node), Some(limit.node));
    }
    let found = nodes(&view, "identifier", "found");
    assert_eq!(
        facts.resolve(found[1]).map(|binding| binding.name.as_str()),
        Some("found")
    );
    assert!(facts.resolve(node(&view, "identifier", "use_it")).is_none());
    assert_eq!(
        facts.declared(limit.node).map(|binding| binding.name.as_str()),
        Some("limit")
    );
    assert!(facts.declared(reads[1]).is_none());
    assert!(
        facts
            .all()
            .iter()
            .all(|binding| binding.live.is_none() || binding.name == "add")
    );
}

#[test]
fn facts_are_built_once_per_file_and_again_for_the_next() {
    let first = file("fn a() { let x = 1; }");
    let built = View::of(&first).bindings();
    assert!(Rc::ptr_eq(&built, &View::of(&first).bindings()));
    let second = file("fn b() { let y = 2; }");
    assert!(!Rc::ptr_eq(&built, &View::of(&second).bindings()));
}
