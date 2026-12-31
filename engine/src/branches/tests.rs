use super::guards::condition::{Operator, if_head, joined, negated};
use super::guards::reading::{has_no_side_effects, tests_type};
use super::names::own_key;
use super::{Found, Function, branch_findings};
use crate::near::tree::{Node, Tree, make, none};
use std::collections::HashSet;
use std::sync::Arc;

fn valued(kind: &'static str, value: &str, children: Vec<Tree>) -> Tree {
    Arc::new(Node {
        value: Some(value.into()),
        ..make(kind, children)
    })
}

fn written(kind: &'static str, value: &str, text: &str) -> Tree {
    let node = valued(kind, value, Vec::new());
    Arc::new(Node {
        text: Some(text.into()),
        ..Node::clone(&node)
    })
}

fn name(value: &str) -> Tree {
    let node = written("name", value, value);
    Arc::new(Node {
        binding: Some("bound".into()),
        ..Node::clone(&node)
    })
}

fn number(value: &str) -> Tree {
    let node = written("literal", value, value);
    Arc::new(Node {
        literal: Some("number".into()),
        ..Node::clone(&node)
    })
}

fn of(kind: &'static str, children: &[&Tree]) -> Tree {
    Arc::new(make(kind, children.iter().copied().cloned().collect()))
}

fn binary(operator: &str, left: &Tree, right: &Tree) -> Tree {
    let node = valued("binary", operator, vec![left.clone(), right.clone()]);
    Arc::new(Node {
        text: Some("test".into()),
        ..Node::clone(&node)
    })
}

fn declared(value: &str) -> Tree {
    of("declare", &[&none(), &name(value), &none()])
}

fn used(value: &str) -> Tree {
    of("evaluate", &[&name(value)])
}

fn call(callee: &Tree) -> Tree {
    of("call", &[callee])
}

fn method(owner: &Tree, value: &str) -> Tree {
    valued("member", value, vec![owner.clone()])
}

fn body(names: &[&str]) -> Tree {
    let runs: Vec<Tree> = names.iter().map(|name| used(name)).collect();
    Arc::new(make("block", runs))
}

fn found(file: &str, statement: &Tree, addressed: &[&str]) -> Vec<Found> {
    let tree = of(
        "function",
        &[&none(), &of("parameters", &[]), &of("block", &[statement])],
    );
    let addressed: HashSet<_> = addressed.iter().map(|name| (*name).into()).collect();
    branch_findings(&Function {
        file,
        tree: &tree,
        addressed,
    })
}

#[test]
fn a_key_ignores_the_spelling_of_names_the_branch_declares() {
    let arm = |value: &str| of("block", &[&declared(value), &used(value)]);
    let early = |value: &str| of("block", &[&used(value), &declared(value)]);
    let looped = |value: &str| of("foreach", &[&none(), &name(value), &name("list"), &body(&[value])]);
    assert_eq!(own_key(&arm("a")), own_key(&arm("b")));
    assert_eq!(own_key(&looped("a")), own_key(&looped("b")));
    let caught = |value: &str| valued("statement", "catch", vec![name(value), body(&[value])]);
    let nested = |value: &str| of("block", &[&of("evaluate", &[&declared(value)]), &used(value)]);
    assert_eq!(own_key(&declared("a")), own_key(&declared("b")));
    assert_eq!(own_key(&caught("a")), own_key(&caught("b")));
    assert_eq!(own_key(&nested("a")), own_key(&nested("b")));
    assert_ne!(own_key(&early("a")), own_key(&early("b")));
    assert_ne!(own_key(&used("a")), own_key(&used("b")));
}

#[test]
fn conditions_get_parentheses_only_where_they_need_them() {
    let joined = |node: Tree, file: &str| joined(&[&node, &node], Operator::And, file);
    let cases = [
        (name("a"), "a && a"),
        (written("unary", "!", "!a"), "!a && !a"),
        (written("unary", "-", "-a"), "(-a) && (-a)"),
        (written("binary", "&&", "b && c"), "b && c && b && c"),
        (written("binary", "||", "b || c"), "(b || c) && (b || c)"),
        (written("binary", "<", "b < c"), "b < c && b < c"),
        (written("binary", "??", "b ?? c"), "(b ?? c) && (b ?? c)"),
        (written("conditional", "?", "b ? c : d"), "(b ? c : d) && (b ? c : d)"),
    ];
    for (node, expected) in cases {
        assert_eq!(joined(node, "a.ts"), expected);
    }
    assert_eq!(joined(name("a"), "a.py"), "a and a");
    let either = |file: &str| super::guards::condition::joined(&[&name("a"), &name("b")], Operator::Or, file);
    assert_eq!([either("a.py"), either("a.ts")], ["a or b", "a || b"]);
}

#[test]
fn a_negated_condition_drops_its_own_negation() {
    let not_a = Node {
        children: vec![name("a")],
        ..Node::clone(&written("unary", "!", "!a"))
    };
    assert_eq!(negated(&not_a, "a.ts"), "a");
    assert_eq!(negated(&written("unary", "!", "!a"), "a.ts"), "!(!a)");
    assert_eq!(negated(&written("unary", "-", "-a"), "a.ts"), "!(-a)");
    assert_eq!(negated(&written("binary", "<", "a < b"), "a.ts"), "!(a < b)");
    assert_eq!(negated(&name("a"), "a.py"), "not a");
}

#[test]
fn an_if_is_spelled_as_its_language_spells_it() {
    let heads = ["a.py", "a.go", "a.ts"].map(|file| if_head("a", file));
    assert_eq!(heads, ["if a:", "if a", "if (a)"]);
}

#[test]
fn only_calls_that_read_leave_a_condition_without_side_effects() {
    let user = name("user");
    for reads in ["getName", "size", "is", "has_items", "startsWith"] {
        assert!(has_no_side_effects(&call(&method(&user, reads))), "{reads}");
    }
    for changes in ["save", "issue", "getter", "canal"] {
        assert!(!has_no_side_effects(&call(&method(&user, changes))), "{changes}");
    }
    assert!(has_no_side_effects(&call(&name("len"))));
    assert!(has_no_side_effects(&call(&valued("name", "len", Vec::new()))));
    assert!(!has_no_side_effects(&call(&name("save"))));
    assert!(!has_no_side_effects(&call(&call(&name("len")))));
    assert!(!has_no_side_effects(&of("call", &[&method(&user, "getName"), &user])));
    assert!(!has_no_side_effects(&valued("unary", "++", vec![user.clone()])));
    assert!(!has_no_side_effects(&of("assign", &[&user, &user])));
}

#[test]
fn a_pattern_tests_the_type_of_a_value() {
    let tests = |value: &str| tests_type(&[], Some(&valued("expression", value, Vec::new())));
    assert!(tests("type_pattern:String s"));
    assert!(!tests("a pattern:x"));
    assert!(!tests("pattern"));
    assert!(tests_type(&[&of("type", &[])], None));
}

/// How many findings make one arm of the first and the last arm of a chain, past the test between them.
fn merged_past(between: &Tree) -> usize {
    merged_over(&name("x"), between)
}

fn merged_over(x: &Tree, between: &Tree) -> usize {
    let same = body(&["a", "b"]);
    let last = of("if", &[&binary("==", x, &number("3")), &same, &none()]);
    let middle = of("if", &[between, &body(&["c", "d"]), &of("block", &[&last])]);
    let chain = of("if", &[&binary("==", x, &number("1")), &same, &of("block", &[&middle])]);
    found("a.ts", &chain, &[])
        .iter()
        .filter(|found| found.is_repeat)
        .count()
}

#[test]
fn arms_merge_past_a_test_that_cannot_change_them() {
    let x = name("x");
    assert_eq!(merged_past(&binary("==", &x, &number("2"))), 1);
    assert_eq!(merged_past(&binary("==", &name("y"), &name("z"))), 1);
    assert_eq!(merged_past(&binary("==", &x, &number("1"))), 0);
    assert_eq!(merged_past(&binary("==", &x, &name("limit"))), 0);
    assert_eq!(merged_past(&call(&method(&x, "push"))), 0);
    let field = |value: &str| method(&of("this", &[]), value);
    assert_eq!(merged_over(&field("x"), &binary("==", &field("x"), &number("2"))), 1);
    assert_eq!(merged_over(&field("x"), &binary("==", &field("x"), &number("1"))), 0);
}

#[test]
fn a_shared_call_stays_behind_a_test_of_a_name_whose_address_is_taken() {
    let run = of("evaluate", &[&call(&name("run"))]);
    let arm = |last: &str| of("block", &[&run, &used(last)]);
    let branch = of("if", &[&name("ready"), &arm("a"), &arm("b")]);
    assert_eq!(found("a.go", &branch, &[]).len(), 1);
    assert_eq!(found("a.go", &branch, &["ready"]).len(), 0);
}
