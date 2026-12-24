use serde_json::{Value, json};

mod index_support;
use index_support::{build, compile, scratch, set};

const LIBRARY: [(&str, &str); 5] = [
    (
        "org/springframework/stereotype/Service.java",
        "package org.springframework.stereotype; import java.lang.annotation.*; @Retention(RetentionPolicy.RUNTIME) \
         public @interface Service {}",
    ),
    (
        "lib/Handled.java",
        "package lib; import java.lang.annotation.*; @Retention(RetentionPolicy.RUNTIME) public @interface Handled {}",
    ),
    ("lib/Listener.java", "package lib; public interface Listener { void changed(); }"),
    ("py4j/Gateway.java", "package py4j; public class Gateway { public Gateway(Object entry) {} }"),
    ("lib/Bus.java", "package lib; public class Bus { public static void add(Object found) {} }"),
];
const SHOP: &str = "public class Shop {\n\
    public int price() { return 1; }\n\
    public int stale(int count, String[] names) { return count; }\n\
    }";
const USER: &str = "class Prices { int money(Shop shop) { return shop.price(); } }";

struct Case<'a> {
    shop: &'a str,
    user: &'a str,
    test: &'a str,
    resource: &'a str,
    published: bool,
}

impl<'a> Case<'a> {
    fn new(shop: &'a str, user: &'a str) -> Case<'a> {
        Case { shop, user, test: "class ShopTest {}", resource: "", published: false }
    }

    fn run(&self, name: &str) -> Vec<Value> {
        let root = scratch(name);
        let inside = |code: &str| format!("package app; import lib.*; import org.springframework.stereotype.*; {code}");
        compile(&root, "library", &LIBRARY, &[]);
        compile(&root, "core", &[("app/Shop.java", &inside(self.shop))], &["library"]);
        compile(&root, "web", &[("app/User.java", &inside(self.user))], &["library", "core"]);
        compile(&root, "tests", &[("app/ShopTest.java", &inside(self.test))], &["library", "core", "web"]);
        let resources = root.join("resources");
        std::fs::create_dir_all(&resources).expect("resources");
        std::fs::write(resources.join("page.html"), self.resource).expect("resource");
        let requests = [
            json!({ "id": "core", "published": self.published, "sets": [set(&root, "main", "core")] }),
            json!({ "id": "web", "needs": ["core"], "published": false, "resources": [resources],
                "sets": [set(&root, "main", "web"), set(&root, "test", "tests")] }),
        ];
        let built = build(&root, "inbox", &requests, json!([{ "id": "core" }, { "id": "web", "needs": ["core"] }]));
        let _ = std::fs::remove_dir_all(&root);
        built.report["findings"].as_array().expect("rows").clone()
    }
}

fn symbols(rows: &[Value]) -> Vec<&str> {
    rows.iter().map(|row| row["symbol"].as_str().expect("symbol")).collect()
}

fn reported(name: &str, shop: &str, user: &str, expected: &[&str]) {
    let rows = Case::new(shop, user).run(name);
    assert_eq!(symbols(&rows), expected, "{name}: {rows:?}");
}

#[test]
fn a_method_no_module_calls_is_reported_where_it_is_declared() {
    let rows = Case::new(SHOP, USER).run("unused");
    assert_eq!(symbols(&rows), ["app.Shop#stale(int, String[])"]);
    assert_eq!(rows[0]["rule"], "coupling/unused-method");
    assert_eq!(rows[0]["line"], 3);
    assert_eq!(rows[0]["values"]["callers"], "nothing in the build calls it");
}

#[test]
fn a_method_only_tests_call_says_so() {
    let test = "class ShopTest { int go() { return new Shop().stale(1, null); } }";
    let rows = Case { test, ..Case::new(SHOP, USER) }.run("tested");
    assert_eq!(symbols(&rows), ["app.Shop#stale(int, String[])"]);
    assert_eq!(rows[0]["values"]["callers"], "only tests call it");
}

#[test]
fn a_name_in_a_text_a_published_module_and_an_unused_class_are_left_alone() {
    let named = Case { resource: "<p>${shop.stale(1)}</p>", ..Case::new(SHOP, USER) };
    assert!(named.run("template").is_empty());
    assert!(Case { published: true, ..Case::new(SHOP, USER) }.run("published").is_empty());
    reported("unused class", SHOP, "class Prices {}", &[]);
}

#[test]
fn a_method_another_type_answers_for_is_left_alone() {
    let api = "interface Shop { void open(); } class Corner implements Shop { public void open() {} }";
    reported("interface call", api, "class Prices { void go(Shop shop, Corner corner) { shop.open(); } }", &[]);
    reported("implementation call", api, "class Prices { void go(Shop shop, Corner corner) { corner.open(); } }", &[]);
    let inherited = "class Shop { public void changed() {} } class Corner extends Shop implements Listener {}";
    let user = "class Prices { void go(Shop shop) { Bus.add(new Corner()); } }";
    reported("inherited implementation", inherited, user, &[]);
    let outside = "class Shop implements Listener { public void changed() {} }";
    reported("outside interface", outside, "class Prices { Shop shop = new Shop(); }", &[]);
}

#[test]
fn an_unused_interface_method_is_one_finding_at_the_interface() {
    let api = "interface Shop { void open(); void sell(); } class Corner implements Shop { public void open() {} \
        public void sell() {} }";
    let user = "class Prices { void go(Shop shop, Corner corner) { shop.open(); } }";
    reported("one finding", api, user, &["app.Shop#sell()"]);
}

#[test]
fn a_method_a_framework_can_call_is_left_alone() {
    let user = "class Prices { Shop shop; }";
    for (name, shop) in [
        ("annotated method", "class Shop { @Handled public void pay() {} }"),
        ("annotated type", "@Handled class Shop { public void pay() {} }"),
        ("annotated implementation", "interface Shop { void pay(); } @Handled class Corner implements Shop { public void pay() {} }"),
        ("accessors", "class Shop { public int getSize() { return 1; } public boolean isOpen() { return true; } public void setSize(int size) {} }"),
        ("record accessor", "record Shop(int size) {}"),
        ("enum", "enum Shop { SMALL; @Override public String toString() { return \"small\"; } }"),
        ("conversion", "class Shop { public static Shop of(String text) { return null; } }"),
        ("shutdown", "class Shop { public void shutdown() {} }"),
        ("managed bean", "interface ShopMBean { void reset(); } class Shop implements ShopMBean { public void reset() {} }"),
        ("comparison", "class Shop implements Comparable<Shop> { public int compareTo(Shop other) { return 0; } }"),
        ("odd accessors", "class Shop { int jRaft; public void setjRaft(int jRaft) {} public int jRaft() { return jRaft; } }"),
        ("generated", "/* Generated By:JavaCC */ class Shop { public void pay() {} }"),
        ("private", "class Shop { private void pay() {} }"),
        ("own call", "class Shop { static final boolean LOG = false; Shop() { if (LOG) { pay(); } } void pay() {} }"),
    ] {
        reported(name, shop, user, &[]);
    }
    let bridged = "class Prices { Shop shop; Object gateway() { return new py4j.Gateway(shop); } }";
    reported("bridge", "class Shop { public void pay() {} }", bridged, &[]);
    reported("handed on", "class Shop { public void pay() {} }", "class Prices { Shop shop; { Bus.add(Shop.class); } }", &[]);
}

#[test]
fn a_service_is_judged_like_any_other_class() {
    let service = "@Service class Shop implements Runnable { public void run() {} @Deprecated public void pay() {} }";
    reported("service", service, "class Prices {}", &["app.Shop#pay()"]);
}

#[test]
fn overloads_and_nested_types_are_told_apart() {
    let shop = "class Shop { static class Till {\n\
        void add(java.util.List<String> all) {}\n\
        void add(int one) {}\n\
        <T extends Number> void put(T one, int... more) {} } }";
    let rows = Case::new(shop, "class Prices { void go(Shop.Till till) { till.add(1); } }").run("overloads");
    assert_eq!(symbols(&rows), ["app.Shop$Till#add(List)", "app.Shop$Till#put(Number, int[])"]);
    assert_eq!([&rows[0]["line"], &rows[1]["line"]], [2, 4]);
}
