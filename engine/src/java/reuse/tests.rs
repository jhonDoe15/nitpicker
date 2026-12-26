//! The Java units, checked against what the TypeScript trees give for the same source
//! (`languages/java/adapters/near-duplicates/tree/units.test.mts` and `annotated-varargs.test.mts`).
use serde_json::{Value, json};

fn units_of(source: &str) -> Vec<Value> {
    super::parse_units(source, "A.java")
        .expect("units")
        .into_iter()
        .map(|unit| serde_json::to_value(unit).expect("json"))
        .collect()
}

fn names_of(source: &str) -> Vec<String> {
    units_of(source)
        .iter()
        .map(|unit| unit["name"].as_str().expect("name").to_string())
        .collect()
}

fn nodes_of<'a>(tree: &'a Value, found: &mut Vec<&'a Value>) {
    found.push(tree);
    for child in tree["children"].as_array().expect("children") {
        nodes_of(child, found);
    }
}

/// The name nodes of every unit that read `text`.
fn reads_of(source: &str, text: &str) -> Vec<Value> {
    let units = units_of(source);
    let mut found = Vec::new();
    for unit in &units {
        nodes_of(&unit["tree"], &mut found);
    }
    found
        .into_iter()
        .filter(|node| node["kind"] == "name" && node["text"] == text)
        .cloned()
        .collect()
}

#[test]
fn a_method_is_a_unit_with_its_tree() {
    let source = "package p;\nclass A {\n  int get() { return 1; }\n}\n";
    let expected = json!({
        "id": "A.java#A.get()",
        "file": "A.java",
        "name": "A.get()",
        "start": 3,
        "end": 3,
        "tokens": 9,
        "final": false,
        "tree": {
            "kind": "function", "start": 3, "end": 3,
            "children": [
                { "kind": "type", "value": "int", "children": [], "start": 3, "end": 3 },
                { "kind": "parameters", "children": [], "start": 3, "end": 3 },
                {
                    "kind": "block", "start": 3, "end": 3,
                    "children": [{
                        "kind": "return", "start": 3, "end": 3,
                        "children": [{ "kind": "literal", "literal": "number", "value": "1", "children": [], "start": 3, "end": 3 }]
                    }]
                }
            ]
        }
    });
    assert_eq!(units_of(source), vec![expected]);
}

#[test]
fn overloads_are_named_by_their_parameter_types() {
    assert_eq!(
        names_of("class A { void m(int x) {} void m(String x) {} }"),
        ["A.m(int)", "A.m(String)"]
    );
}

#[test]
fn a_constructor_is_named_init() {
    assert_eq!(
        names_of("class A { A() {} A(int x) {} }"),
        ["A.<init>()", "A.<init>(int)"]
    );
}

#[test]
fn a_compact_record_constructor_is_a_unit() {
    assert_eq!(names_of("record P(int x) { P { } }"), ["P.<init>()"]);
}

#[test]
fn a_lambda_field_is_named_by_the_field() {
    assert_eq!(names_of("class A { Runnable r = () -> { }; }"), ["A.r"]);
}

#[test]
fn an_anonymous_class_is_named_by_the_type_it_creates() {
    assert_eq!(
        names_of("class A { static { Object o = foo(new Runnable() { public void run() { } }); } }"),
        ["A.new Runnable.run()"]
    );
}

#[test]
fn an_enum_constant_body_adds_the_constant() {
    assert_eq!(names_of("enum M { ON { void run() { } }; }"), ["M.ON.run()"]);
}

#[test]
fn a_name_that_comes_again_is_numbered() {
    assert_eq!(
        names_of("class A { void m() {} } class B { void m() {} } class A { void m() {} }"),
        ["A.m()", "B.m()", "A.m()#2"]
    );
}

#[test]
fn a_field_of_the_class_reads_as_its_qualified_name() {
    let reads = reads_of("package p;\nclass A { int f; int get() { return f; } }", "f");
    assert_eq!(reads.len(), 1);
    assert_eq!(
        (
            reads[0]["value"].as_str(),
            reads[0]["binding"].as_str(),
            reads[0]["unstable"].is_null()
        ),
        (Some("p.A#f"), Some("free"), true)
    );
}

#[test]
fn a_call_without_a_receiver_reads_as_the_method_of_the_class() {
    let reads = reads_of(
        "package p;\nclass A { void helper() { } void run() { helper(); } }",
        "helper",
    );
    assert_eq!(reads.len(), 1);
    assert_eq!(
        (reads[0]["value"].as_str(), reads[0]["binding"].as_str()),
        (Some("p.A#helper()"), Some("free"))
    );
}

#[test]
fn a_volatile_field_read_is_unstable() {
    let source = "class A { volatile int v; int plain; int get() { return v + plain; } }";
    assert_eq!(reads_of(source, "v")[0]["unstable"], true);
    assert!(reads_of(source, "plain")[0]["unstable"].is_null());
}

#[test]
fn a_private_or_static_method_is_final() {
    let units =
        units_of("class A { private int a() { return 1; } static int b() { return 1; } int c() { return 1; } A() {} }");
    assert_eq!(
        units
            .iter()
            .map(|unit| unit["final"].as_bool().expect("final"))
            .collect::<Vec<_>>(),
        [true, true, false, false]
    );
}

#[test]
fn tokens_count_words_quoted_text_and_other_characters() {
    let units = units_of("class A { String s() { return \"a b\" + 'c'; } }");
    assert_eq!(units[0]["tokens"], 11);
}

#[test]
fn a_varargs_parameter_with_an_annotation_before_the_ellipsis_reads_as_a_plain_one() {
    let source = "class Urls { String u(String path, Object @Nullable ... params) { return path + params; } }";
    assert_eq!(names_of(source), ["Urls.u(String,Object)"]);
    assert_eq!(reads_of(source, "params")[0]["binding"], "bound");
}

#[test]
fn a_type_written_with_its_package_reads_as_the_imported_one() {
    let imported = "import java.util.Objects;\nclass A { int f(Shop java) { return Objects.hash(java); } }\n";
    let written = "class A { int f(Shop shop) { return java . util.Objects.hash(shop); } }\n";
    let value = |source: &str, text: &str| reads_of(source, text).first().map(|node| node["value"].clone());

    assert_eq!(value(imported, "Objects"), Some(json!("java.util.Objects")));
    assert_eq!(value(written, "java.util.Objects"), Some(json!("java.util.Objects")));
}

#[test]
fn a_member_of_an_own_name_is_no_type() {
    for source in [
        "class A { int f(Shop shop) { return shop.part.Size.hash(); } }\n",
        "class A { Shop shop; int f() { return shop.part.Size.hash(); } }\n",
        "class A { int f(Shop b) { return shop.Size.hash(); } }\n",
        "class A { int f(Shop b) { return shop.somePart.Size.hash(); } }\n",
        "class A { Shop shop; int f(Shop b) { return this.shop.Size.hash(); } }\n",
        "class A extends B { int f(Shop b) { return super.shop.Size.hash(); } }\n",
        "class A { int f(Shop b) { return shop.part.size.hash(); } }\n",
    ] {
        let written = source
            .split("return ")
            .nth(1)
            .and_then(|rest| rest.split(".hash").next())
            .expect("written");
        assert_eq!(reads_of(source, written), Vec::<Value>::new(), "{source}");
    }
}
