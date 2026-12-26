use serde_json::{Value, json};
use std::sync::atomic::{AtomicUsize, Ordering};

mod index_support;
use index_support::{build, compile, scratch, set};

static RUNS: AtomicUsize = AtomicUsize::new(0);
const LIBRARY: [(&str, &str); 2] = [
    ("lib/Handled.java", "package lib; public @interface Handled {}"),
    (
        "lib/Pricing.java",
        "package lib; public interface Pricing { int quote(int weight, String channel); }",
    ),
];
const RATE: &str = "interface Rate {\nint quote(int weight,\nString country,\nString channel);\n}";
const AIR: &str =
    "class AirRate implements Rate { public int quote(int weight, String country, String channel) { return weight; } }";
const SEA: &str = "class SeaRate implements Rate { public int quote(int weight, String country, String channel) { return country.length(); } }";
const USER: &str = "class Prices { int go(Rate rate) { return rate.quote(1, \"DE\", \"web\"); } }";

fn rows(sources: &[&str], published: bool) -> Vec<Value> {
    let root = scratch(&format!("unread-{}", RUNS.fetch_add(1, Ordering::Relaxed)));
    let named: Vec<(String, String)> = sources
        .iter()
        .enumerate()
        .map(|(at, code)| {
            (
                format!("app/File{at}.java"),
                format!("package app; import lib.*; {code}"),
            )
        })
        .collect();
    let files: Vec<(&str, &str)> = named
        .iter()
        .map(|(name, code)| (name.as_str(), code.as_str()))
        .collect();
    compile(&root, "library", &LIBRARY, &[]);
    compile(&root, "core", &files, &["library"]);
    let request = json!({ "id": "core", "published": published, "sets": [set(&root, "main", "core")] });
    let built = build(&root, "inbox", &[request], &json!([{ "id": "core" }]));
    let _ = std::fs::remove_dir_all(&root);
    let found = built.report["findings"].as_array().expect("rows").iter();
    found
        .filter(|row| row["rule"] == "coupling/unread-parameter")
        .cloned()
        .collect()
}

fn found(sources: &[&str]) -> Vec<String> {
    let place = |row: &Value| format!("{} {}", row["line"], row["symbol"].as_str().expect("symbol"));
    rows(sources, false).iter().map(place).collect()
}

fn quiet(cases: &[(&str, &[&str])]) {
    let loud = cases
        .iter()
        .filter(|(_, sources)| !found(sources).is_empty())
        .map(|(reason, _)| *reason);
    assert_eq!(loud.collect::<Vec<_>>(), Vec::<&str>::new());
}

#[test]
fn a_parameter_no_implementation_reads_is_one_finding_at_the_interface() {
    let rows = rows(&[RATE, AIR, SEA, USER], false);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0]["line"], 4);
    assert_eq!(rows[0]["symbol"], "app.Rate#quote(int, String, String):channel");
    assert_eq!(
        rows[0]["values"],
        json!({ "method": "quote", "parameter": "channel", "implementations": "2" })
    );
}

#[test]
fn an_abstract_method_and_a_deeper_override_count_too() {
    let base = "abstract class Shape {\nabstract boolean holds(Object config, int x);\n}";
    let circle = "class Circle extends Shape { boolean holds(Object config, int x) { return x > 1; } }";
    let ring = "class Ring extends Circle { @Override boolean holds(Object setup, int x) { return x > 2; } }";
    let user = "class Map { boolean go(Shape shape) { return shape.holds(null, 1); } }";
    assert_eq!(
        found(&[base, circle, ring, user]),
        ["2 app.Shape#holds(Object, int):config"]
    );
}

#[test]
fn a_parameter_that_one_body_reads_is_left_alone() {
    let reads = |body: &str| {
        format!(
            "class SeaRate implements Rate {{ public int quote(int weight, String country, String channel) {{ {body} }} }}"
        )
    };
    for body in [
        "return country.length() + channel.length();",
        "Runnable late = () -> System.out.println(channel); late.run(); return country.length();",
        "return new AirRate().quote(weight, country, channel);",
        "return country.length() + new Object() { int size() { return channel.length(); } }.size();",
    ] {
        assert_eq!(found(&[RATE, AIR, &reads(body), USER]), Vec::<String>::new(), "{body}");
    }
    let default =
        "interface Rate { default int quote(int weight, String country, String channel) { return channel.length(); } }";
    assert_eq!(
        found(&[default, AIR, SEA, USER]),
        Vec::<String>::new(),
        "default method"
    );
}

#[test]
fn a_signature_something_else_fixes_is_left_alone() {
    let marked = "interface Rate { @Handled int quote(int weight, String country, String channel); }";
    let parameter = "interface Rate { int quote(int weight, String country, @Handled String channel); }";
    let named = "interface Rate { int quote(int weight, String country, String unusedChannel); }";
    let ours = "class Air implements Pricing { public int quote(int weight, String channel) { return weight; } }";
    let caller =
        "class Prices { int go(Pricing pricing) { return pricing.quote(1, \"web\") + new Air().quote(1, \"web\"); } }";
    quiet(&[
        ("an annotated method", &[marked, AIR, SEA, USER]),
        ("an annotated parameter", &[parameter, AIR, SEA, USER]),
        ("a name that says so", &[named, AIR, SEA, USER]),
        ("a library interface", &[ours, caller]),
    ]);
    let public = format!("public class File0 {{ public {RATE} }}");
    let implementation = AIR.replace("implements Rate", "implements File0.Rate");
    assert!(
        rows(&[&public, &implementation], true).is_empty(),
        "public in a published module"
    );
    assert_eq!(rows(&[RATE, AIR], true).len(), 2, "not public in a published module");
}

#[test]
fn an_interface_with_a_body_that_cannot_be_judged_is_left_alone() {
    let lambda = "class Setup { Rate rate = (weight, country, channel) -> channel.length(); }";
    let reference =
        "class Setup { static int of(int a, String b, String c) { return c.length(); } Rate rate = Setup::of; }";
    let own = "interface Rate { int quote(int weight, String country, String channel); static Rate of() { return (w, c, h) -> h.length(); } }";
    let hook = "abstract class Hook { void renamed(String before, String after) {} }";
    let user = "class Prices { void go(Hook hook) { hook.renamed(\"a\", \"b\"); } }";
    let none = "class Prices { int go(Rate rate) { return rate.quote(1, \"DE\", \"web\"); } }";
    let stub = "class Stub implements Rate { public int quote(int w, String c, String h) { throw new UnsupportedOperationException(); } }";
    quiet(&[
        ("a lambda that reads it", &[RATE, AIR, lambda, USER]),
        ("a lambda in the interface itself", &[own, AIR, USER]),
        ("a method reference", &[RATE, AIR, reference, USER]),
        ("an empty hook", &[hook, user]),
        ("no implementation", &[RATE, none]),
        ("only a stub", &[RATE, stub, USER]),
    ]);
}

#[test]
fn an_implementation_that_only_throws_does_not_count_as_reading() {
    let stub = "class Stub implements Rate { public int quote(int w, String c, String h) { throw new UnsupportedOperationException(); } }";
    assert_eq!(
        found(&[RATE, AIR, SEA, stub, USER]),
        ["4 app.Rate#quote(int, String, String):channel"]
    );
}

#[test]
fn an_implementation_that_throws_with_the_parameter_reads_it() {
    let refusing = "class Refusing implements Rate { public int quote(int w, String c, String h) { throw new IllegalArgumentException(\"no \" + h); } }";
    let base = "class Quiet { void send(String text, int times) {} }";
    let loud = "class Loud extends Quiet { @Override void send(String text, int times) { System.out.println(text); } }";
    let strict = "class Strict extends Quiet { @Override void send(String text, int times) { throw new IllegalStateException(\"\" + times); } }";
    let user = "class Desk { void go(Quiet quiet) { quiet.send(\"a\", 1); } }";
    quiet(&[
        ("beside other implementations", &[RATE, AIR, SEA, refusing, USER]),
        ("below an empty method", &[base, loud, strict, user]),
    ]);
}

#[test]
fn a_parameter_another_interface_needs_is_left_alone() {
    let other = "interface Other { int quote(int weight, String country, String channel); }";
    let both = "class AirRate implements Rate, Other { public int quote(int weight, String country, String channel) { return country.length(); } }";
    let reads = "class Web implements Other { public int quote(int weight, String country, String channel) { return channel.length(); } }";
    let user = "class Desk { int go(Other other) { return other.quote(1, \"DE\", \"web\"); } }";
    quiet(&[
        ("two interfaces", &[RATE, other, both, reads, USER, user]),
        ("no reader", &[RATE, other, both, USER, user]),
    ]);
}

#[test]
fn a_parameter_that_only_the_source_reads_is_left_alone() {
    let sea = |members: &str, body: &str, channel: &str| {
        format!(
            "class SeaRate implements Rate {{ {members} public int quote(int weight, String country, {channel} \
             channel) {{ {body} return country.length(); }} }}"
        )
    };
    let removed = sea(
        "static final boolean DEBUG = false;",
        "if (DEBUG) System.out.println(channel);",
        "String",
    );
    let marked = sea("", "", "@SuppressWarnings(\"unused\") String");
    let method = sea("@SuppressWarnings(\"unused\")", "", "String");
    quiet(&[
        ("a removed read", &[RATE, AIR, &removed, USER]),
        ("a marked parameter", &[RATE, AIR, &marked, USER]),
        ("a marked method", &[RATE, AIR, &method, USER]),
    ]);
    let commented = sea("", "/* channel */", "String");
    let method = sea("void channel() {}", "channel();", "String");
    let field = sea("SeaRate other; int channel;", "other.channel = 1;", "String");
    for form in [commented, method, field] {
        assert_eq!(
            found(&[RATE, AIR, &form, USER]),
            ["4 app.Rate#quote(int, String, String):channel"],
            "{form}"
        );
    }
}
