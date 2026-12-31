//! The Java definitions, checked against what `readJvmDefinitions` gives for the same source
//! (`languages/java/adapters/reuse/source/jvm-definitions.test.mts`); the full parity runs in
//! `languages/java/adapters/reuse/units/engine-definitions.test.mts` against the built engine.
use crate::java::tokens::tokenize;
use serde_json::{Value, json};

fn read(source: &str) -> Value {
    serde_json::to_value(super::read(source)).expect("json")
}

fn texts(source: &str) -> Vec<String> {
    tokenize(source, false)
        .into_iter()
        .map(|token| token.text.to_string())
        .collect()
}

#[test]
fn comments_strings_text_blocks_and_characters_are_single_tokens() {
    let source = "a /* b */ \"c\\\"d\" // e\n'\\u0041' \"\"\"\n  x \"\" y\n  \"\"\" 0x1F 1_000L 2.5e3 >>>= ... ::";
    let expected = [
        "a",
        "\"c\\\"d\"",
        "'\\u0041'",
        "\"\"\"\n  x \"\" y\n  \"\"\"",
        "0x1F",
        "1_000L",
        "2.5e3",
        ">>>=",
        "...",
        "::",
    ];
    assert_eq!(texts(source), expected);
}

#[test]
fn an_open_string_ends_before_the_line_break() {
    assert_eq!(texts("\"open\nnext"), ["\"open", "next"]);
}

#[test]
fn tokens_carry_their_line_across_comments() {
    let lines: Vec<u32> = tokenize("a\n/* one\ntwo */ b\n\nc", false)
        .iter()
        .map(|token| token.line)
        .collect();
    assert_eq!(lines, [1, 3, 5]);
}

#[test]
fn unicode_identifiers_and_the_byte_order_mark() {
    assert_eq!(
        texts("\u{FEFF}class Größe { int ñ; }"),
        ["class", "Größe", "{", "int", "ñ", ";", "}"]
    );
}

#[test]
fn the_header_reads_the_package_and_every_kind_of_import() {
    let parsed = read(
        "package a.b;\nimport java.util.List;\nimport static java.lang.Math.max;\nimport java.io.*;\nclass A {}\n",
    );
    assert_eq!(parsed["packageName"], "a.b");
    assert_eq!(
        parsed["imports"],
        json!([
            { "path": "java.util.List", "wildcard": false, "static": false },
            { "path": "java.lang.Math.max", "wildcard": false, "static": true },
            { "path": "java.io", "wildcard": true, "static": false },
        ])
    );
    assert_eq!(parsed["headerEnd"], 29);
}

#[test]
fn a_class_and_its_static_members_are_definitions() {
    let source = "package p;\npublic class A extends B {\n  static final int MAX = 1 + 2;\n  private static String name() { return \"\"; }\n  int plain;\n  A() {}\n}\n";
    let parsed = read(source);
    let definitions = parsed["definitions"].as_array().expect("definitions");
    let names: Vec<(&str, &str)> = definitions
        .iter()
        .map(|item| {
            (
                item["name"].as_str().expect("name"),
                item["kind"].as_str().expect("kind"),
            )
        })
        .collect();
    assert_eq!(names, [("A", "class"), ("MAX", "const"), ("name", "function")]);
    assert_eq!(definitions[0]["line"], 2);
    assert_eq!(definitions[0]["lines"], 6);
    assert_eq!(definitions[0]["exportNames"], json!(["A"]));
    assert_eq!(definitions[1]["owner"], "A");
    assert_eq!(definitions[1]["supertypes"], "extends B");
    assert_eq!(definitions[1]["literal"], true);
    assert_eq!(definitions[1]["text"], "static final int MAX = 1 + 2 ;");
    assert_eq!(definitions[2]["exported"], false);
    assert_eq!(definitions[2]["exportNames"], json!([]));
    assert_eq!(definitions[2]["overloads"], true);
    assert_eq!(parsed["memberNames"], json!(["A", "MAX", "name", "plain"]));
    assert_eq!(parsed["declaredTypes"], json!(["A"]));
}

#[test]
fn overloads_are_qualified_by_their_parameter_types() {
    let source = "class A {\n  static int f(final int a, @Nullable List<String> b) { return a; }\n  static int f(int a) { return a; }\n}\n";
    let parsed = read(source);
    let qualifiers: Vec<&Value> = parsed["definitions"]
        .as_array()
        .expect("definitions")
        .iter()
        .map(|item| &item["qualifier"])
        .collect();
    assert_eq!(
        qualifiers,
        [&Value::Null, &json!("A.f(int,List<String>)"), &json!("A.f(int)")]
    );
}

#[test]
fn interface_fields_are_constants_and_main_marks_an_entry() {
    let source = "interface I {\n  String NAME = \"n\" + 1;\n  int[] SIZES = {1};\n}\nclass M {\n  public static void main(String[] args) {}\n}\n";
    let parsed = read(source);
    let definitions = parsed["definitions"].as_array().expect("definitions");
    let summary: Vec<(&str, &Value, &Value)> = definitions
        .iter()
        .map(|item| (item["name"].as_str().expect("name"), &item["literal"], &item["entry"]))
        .collect();
    assert_eq!(
        summary,
        [
            ("I", &Value::Null, &Value::Null),
            ("NAME", &json!(true), &Value::Null),
            ("SIZES", &json!(false), &Value::Null),
            ("M", &Value::Null, &json!(true)),
            ("main", &Value::Null, &json!(true)),
        ]
    );
}

#[test]
fn a_discovery_annotation_marks_a_type_as_an_entry() {
    let source = "@AutoService(Processor.class)\npublic final class P {}\n";
    assert_eq!(read(source)["definitions"][0]["entry"], true);
}

#[test]
fn a_name_used_outside_its_definition_is_used_locally() {
    let source = "class A {\n  static int one() { return 1; }\n  static int two() { return one() + 1; }\n}\n";
    let used: Vec<bool> = read(source)["definitions"]
        .as_array()
        .expect("definitions")
        .iter()
        .map(|item| item["usedLocally"].as_bool().expect("used"))
        .collect();
    assert_eq!(used, [false, true, false]);
}
