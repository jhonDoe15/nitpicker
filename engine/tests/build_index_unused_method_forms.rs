use serde_json::{Value, json};
use std::sync::atomic::{AtomicUsize, Ordering};

mod index_support;
use index_support::{build, compile, scratch, set};

static RUNS: AtomicUsize = AtomicUsize::new(0);
const USER: &str = "class Prices { Shop shop; void go() { shop.open(); } }";

fn unused(shop: &str, user: &str) -> Vec<String> {
    let root = scratch(&format!("forms-{}", RUNS.fetch_add(1, Ordering::Relaxed)));
    let inside = |code: &str| format!("package app; import java.util.*; {code}");
    compile(
        &root,
        "core",
        &[("app/Shop.java", &inside(shop)), ("app/Prices.java", &inside(user))],
        &[],
    );
    let request = json!({ "id": "core", "published": false, "sets": [set(&root, "main", "core")] });
    let built = build(&root, "inbox", &[request], &json!([{ "id": "core" }]));
    let _ = std::fs::remove_dir_all(&root);
    let rows = built.report["findings"].as_array().expect("rows").clone();
    let symbol = |row: &Value| row["symbol"].as_str().expect("symbol").to_string();
    rows.iter()
        .filter(|row| row["rule"] == "coupling/unused-method")
        .map(symbol)
        .collect()
}

fn wrong(forms: &[(&str, &str, &[&str])]) -> Vec<String> {
    let judged = |(form, members, expected): &(&str, &str, &[&str])| {
        let found = unused(&format!("class Shop {{ void open() {{}} {members} }}"), USER);
        (found != *expected).then(|| format!("{form}: {found:?} instead of {expected:?}"))
    };
    forms.iter().filter_map(judged).collect()
}

#[test]
fn a_call_of_the_same_name_on_a_library_type_hides_nothing() {
    let forms: [(&str, &str, &[&str]); 3] = [
        (
            "a list",
            "List<String> all = new ArrayList<>(); void add(String one, int times) { all.add(one); }",
            &["app.Shop#add(String, int)"],
        ),
        (
            "a statement",
            "java.sql.PreparedStatement query; void executeQuery(Class<?> type) throws Exception { query.executeQuery(); }",
            &["app.Shop#executeQuery(Class)"],
        ),
        (
            "a method reference",
            "void trim(int size) {} List<String> cut(List<String> all) { return all.stream().map(String::trim).toList(); }",
            &["app.Shop#cut(List)", "app.Shop#trim(int)"],
        ),
    ];
    assert_eq!(wrong(&forms), Vec::<String>::new());
}

#[test]
fn a_method_only_its_own_recursion_calls_is_reported() {
    let forms: [(&str, &str, &[&str]); 3] = [
        (
            "on itself",
            "int down(int left) { return left == 0 ? 0 : down(left - 1); }",
            &["app.Shop#down(int)"],
        ),
        (
            "on another object",
            "int down(Shop next, int left) { return left == 0 ? 0 : next.down(this, left - 1); }",
            &["app.Shop#down(Shop, int)"],
        ),
        (
            "in a lambda",
            "void walk(List<Shop> all) { all.forEach(shop -> shop.walk(all)); }",
            &["app.Shop#walk(List)"],
        ),
    ];
    assert_eq!(wrong(&forms), Vec::<String>::new());
}

#[test]
fn methods_that_only_call_each_other_are_reported() {
    let pair =
        "boolean even(int n) { return n == 0 || odd(n - 1); } boolean odd(int n) { return n != 0 && even(n - 1); }";
    assert_eq!(
        wrong(&[("pair", pair, &["app.Shop#even(int)", "app.Shop#odd(int)"])]),
        Vec::<String>::new()
    );
}

#[test]
fn an_unused_overload_is_reported_when_its_own_class_calls_another_one() {
    let shop = "class Shop { void open() { add(1); } void add(int one) {} void add(int one, int times) {} }";
    assert_eq!(unused(shop, USER), ["app.Shop#add(int, int)"]);
}

#[test]
fn a_recursive_method_that_something_else_calls_is_left_alone() {
    let recursion =
        "class Shop { void open() { down(3); } int down(int left) { return left == 0 ? 0 : down(left - 1); } }";
    assert!(unused(recursion, USER).is_empty());
    let pair = "class Shop { void open() { even(3); } boolean even(int n) { return n == 0 || odd(n - 1); } \
        boolean odd(int n) { return n != 0 && even(n - 1); } }";
    assert!(unused(pair, USER).is_empty());
}

#[test]
fn a_method_whose_only_caller_is_unused_waits_for_the_caller() {
    let chain = "void first() { second(); } void second() {}";
    assert_eq!(wrong(&[("chain", chain, &["app.Shop#first()"])]), Vec::<String>::new());
}

#[test]
fn a_call_that_the_compiler_removed_still_counts() {
    let removed = "static final boolean LOG = false; void trace() {} { if (LOG) { trace(); } }";
    assert_eq!(wrong(&[("own call", removed, &[])]), Vec::<String>::new());
    let shop = "class Shop { static final boolean LOG = false; void open() { Shop other = this; if (LOG) { \
        other.trace(1); } } void trace(int level) {} }";
    assert!(unused(shop, USER).is_empty());
}

#[test]
fn an_overriding_method_that_calls_the_overridden_one_is_left_alone() {
    let family = "class Shop { void open() { settle(1); } void settle(int code) {} } \
        class Corner extends Shop { void settle(int code) { super.settle(code); } }";
    let user = "class Prices { Shop shop = new Corner(); void go() { shop.open(); } }";
    assert!(unused(family, user).is_empty());
}

#[test]
fn a_circle_through_a_private_method_is_reported_without_it() {
    let circle = "int a(int n) { return n == 0 ? 0 : b(n - 1); } int b(int n) { return c(n); } private int c(int n) { return a(n); }";
    let alone = "private int down(int n) { return n == 0 ? 0 : down(n - 1); }";
    let entered = "private int c(int n) { return n == 0 ? 0 : a(n); } int a(int n) { return c(n - 1); } { c(3); }";
    let forms: [(&str, &str, &[&str]); 3] = [
        ("circle", circle, &["app.Shop#a(int)", "app.Shop#b(int)"]),
        ("only private", alone, &[]),
        ("called from outside", entered, &[]),
    ];
    assert_eq!(wrong(&forms), Vec::<String>::new());
}

const NODES: &str = "interface Node { int depth(); } \
    class Leaf implements Node { public int depth() { return 1; } } \
    class Branch implements Node { List<Node> below; \
    public int depth() { int most = 0; for (Node node : below) { most = Math.max(most, node.depth()); } return most + \
    1; } }";

#[test]
fn recursion_through_an_interface_is_reported_at_the_interface() {
    let user = "class Prices { Shop shop; Node top = new Leaf(); void go() { shop.open(); top = new Branch(); } }";
    let shop = format!("class Shop {{ void open() {{}} }} {NODES}");
    assert_eq!(unused(&shop, user), ["app.Node#depth()"]);
    let itself = "class Shop { void open() {} } interface Node { int depth(int left); } class Branch implements Node { \
        public int depth(int left) { return left == 0 ? 0 : depth(left - 1); } }";
    let user = "class Prices { Shop shop; Node top = new Branch(); void go() { shop.open(); } }";
    assert_eq!(unused(itself, user), ["app.Node#depth(int)"]);
}

#[test]
fn recursion_through_an_interface_that_something_enters_is_left_alone() {
    let user = "class Prices { Shop shop; Node top = new Branch(); int go() { shop.open(); return top.depth(); } }";
    let shop = format!("class Shop {{ void open() {{}} }} {NODES}");
    assert!(unused(&shop, user).is_empty());
    let entered = "class Shop { void open() {} } interface Node { int depth(); } interface Sized { int depth(); } \
        class Branch implements Node, Sized { Node next; public int depth() { return next == null ? 0 : next.depth(); \
        } }";
    let user = "class Prices { Shop shop; Sized top = new Branch(); Node other = new Branch(); int go() { shop.open(); return top.depth(); } }";
    assert!(unused(entered, user).is_empty());
}

#[test]
fn an_interface_method_that_something_reaches_through_an_implementation_is_left_alone() {
    let shop = |marked: &str| {
        format!(
            "@interface Scheduled {{}} class Shop {{ void open() {{}} }} interface Node {{ int depth(); }} \
             class Branch implements Node {{ Node next; {marked} public int depth() {{ return next == null ? 0 : \
             next.depth(); }} }}"
        )
    };
    let user = |members: &str| {
        format!(
            "class Prices {{ static final boolean DEBUG = false; Shop shop; Object top = new Branch(); void go() {{ shop.open(); }} {members} }}"
        )
    };
    assert_eq!(unused(&shop(""), &user("")), ["app.Node#depth()"]);
    assert_eq!(unused(&shop("@Deprecated"), &user("")), ["app.Node#depth()"]);
    assert!(unused(&shop("@Scheduled"), &user("")).is_empty());
    assert!(unused(&shop(""), &user("{ if (DEBUG) new Branch().depth(); }")).is_empty());
}
