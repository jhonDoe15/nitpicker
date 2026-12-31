//! The definitions, imports and tokens of single files.
use super::written::Written;
use crate::java::tokens::tokenize;
use serde_json::{Value, json};

fn read(source: &str) -> Value {
    serde_json::to_value(Written::from(&super::read(source, false))).expect("json")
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

fn summary(source: &str, kotlin: bool) -> Vec<String> {
    let read = super::read(source, kotlin);
    let line = |definition: &super::Definition| {
        let shown = definition.qualifier.as_deref().unwrap_or(definition.name);
        let literal = match definition.literal {
            Some(true) => " literal",
            Some(false) => " computed",
            None => "",
        };
        let exported = if definition.exported { "exported" } else { "private" };
        let entry = if definition.entry == Some(true) { " entry" } else { "" };
        format!(
            "{} {shown} line {} {exported}{literal}{entry}",
            definition.kind, definition.line
        )
    };
    read.definitions.iter().map(line).collect()
}

#[test]
fn kotlin_lists_top_level_declarations_and_the_members_of_objects_and_companions() {
    let source = r#"@file:JvmName("Util")
package shop.util

import shop.money.Money as Cash

const val GREETING = "hi"
private val logger = mu.KotlinLogging.logger {}
val banner = "${GREETING}!"

fun <T> List<T>.second(): T = this[1]
fun trim(s: String) =
    s.trim()

fun trim(s: String, n: Int = 1): String = s.trim()
fun trim(@Size(3) vararg all: Map<String, Int>): String = ""

object Registry {
    const val MAX = 3
    fun lookup(name: String): String? = null
}

class Shop(val name: String) {
    fun instance() = 1
    companion object Factory {
        fun create(): Shop = Shop("x")
        @JvmStatic fun main(args: Array<String>) {}
    }
}

typealias Names = List<String>
fun interface Action { fun run() }
"#;
    let expected = [
        "const GREETING line 6 exported literal",
        "const logger line 7 private computed",
        "const banner line 8 exported computed",
        "function second line 10 exported",
        "function trim(String) line 11 exported",
        "function trim(String,Int) line 14 exported",
        "function trim(Map<String,Int>) line 15 exported",
        "class Registry line 17 exported",
        "const Registry.MAX line 18 exported literal",
        "function Registry.lookup line 19 exported",
        "class Shop line 22 exported entry",
        "function Shop.create line 25 exported",
        "function Shop.main line 26 exported entry",
        "type Names line 30 exported",
        "interface Action line 31 exported",
    ];
    assert_eq!(summary(source, true), expected);
}

#[test]
fn a_kotlin_string_template_uses_the_names_in_it() {
    let read = super::read(
        "val greeting = \"hi\"\nval other = 1\nval banner = \"${greeting}!\"\n",
        true,
    );
    let used: Vec<bool> = read
        .definitions
        .iter()
        .map(|definition| definition.used_locally)
        .collect();
    assert_eq!(used, [true, false, false]);
}

#[test]
fn a_framework_finds_a_type_by_its_annotation_behind_other_annotations_and_modifiers() {
    let source = "@hudson.Extension(ordinal = 1)\npublic class Listener {}\n\
        @Extension @Named(\"a\") @javax.inject.Singleton public final class Stacked {}\n\
        public class Builder {\n  @Extension\n  public static class Nested {}\n}\n\
        public class Wiring {\n  @Extension(optional = true) public static Object field;\n  @Plugin void register() {}\n}\n\
        @Extension @Named(\"b\") void notAType() {}\n@Extension";
    let expected = [
        "class Listener line 1 exported entry",
        "class Stacked line 3 exported entry",
        "class Builder line 4 exported entry",
        "class Wiring line 8 exported",
    ];
    assert_eq!(summary(source, false), expected);
}

#[test]
fn unfinished_source_gives_what_it_declares() {
    let cases = [
        ("private", true),
        ("fun = 1", true),
        ("val (a, b) = pair", true),
        ("val = 3", true),
        ("expect class X", true),
        ("import a.", false),
        ("int x", false),
    ];
    for (source, kotlin) in cases {
        assert_eq!(summary(source, kotlin), Vec::<String>::new(), "{source}");
    }
    assert_eq!(summary("val x", true), ["const x line 1 exported computed"]);
    assert_eq!(summary("@[A B]\nval y = 1", true), ["const y line 1 exported literal"]);
}

fn texts_of(source: &str, kotlin: bool) -> Vec<String> {
    let read = super::read(source, kotlin);
    read.definitions
        .iter()
        .map(|definition| read.text(definition))
        .collect()
}

#[test]
fn a_kotlin_expression_goes_on_after_an_operator_at_the_end_of_the_line() {
    let source = "package shop\n\nfun ok(x: String?) = x != null &&\n    value.isNotEmpty()\nfun create() =\n    \
        object : Runnable { override fun run() {} }\nobject Limits { const val MAX = 5 }\n\
        expect fun platform(): String\nvar counter = 0\n";
    assert_eq!(
        texts_of(source, true),
        [
            "fun ok ( x : String ? ) = x != null && value . isNotEmpty ( )",
            "fun create ( ) = object : Runnable { override fun run ( ) { } }",
            "object Limits { const val MAX = 5 }",
            "const val MAX = 5",
        ]
    );
    let read = super::read(source, true);
    let written = serde_json::to_value(Written::from(&read)).expect("json");
    let mut names: Vec<&str> = (written["memberNames"].as_array().expect("names").iter())
        .filter_map(Value::as_str)
        .collect();
    names.sort_unstable();
    assert_eq!(names, ["Limits", "MAX", "counter", "create", "ok", "platform"]);
}

#[test]
fn every_kind_of_java_member_is_told_apart() {
    let source = r#"package shop.money;

public final class Money extends Base implements Comparable<Money>, java.io.Serializable {
  public static final String CURRENCY = "EUR";
  private static final int SCALE = 2 + 1, ROUND = 4;
  static { System.out.println("loaded"); }
  { System.out.println("instance"); }
  public static <T extends Number> Money of(Map<String, T> parts, int... more) { return null; }
  public static Money of(int cents) { return new Money(cents); }
  public static @Deprecated String old() { return ""; }
}
enum Color { RED, GREEN { void paint() {} }; static Color parse(String s) { return RED; } }
record Point(int x, int y) { static Point origin() { return new Point(0, 0); } Point {} }
@interface Marker { String value() default "m"; }
non-sealed abstract class Shape permits Circle { static final String NAME = """
    shape "of" text
    """; }
class A { ; int; }
"#;
    let expected = [
        "class Money line 3 exported",
        "const Money.CURRENCY line 4 exported literal",
        "function Money.of(Map<String,T>,int...) line 8 exported",
        "function Money.of(int) line 9 exported",
        "function Money.old line 10 exported",
        "enum Color line 12 exported",
        "function Color.parse line 12 exported",
        "class Point line 13 exported",
        "function Point.origin line 13 exported",
        "type Marker line 14 exported",
        "class Shape line 15 exported",
        "const Shape.NAME line 15 exported literal",
        "class A line 18 exported",
    ];
    assert_eq!(summary(source, false), expected);
    let read = super::read(source, false);
    let supertypes = read.definitions[1].supertypes.as_deref();
    assert_eq!(
        supertypes,
        Some("extends Base implements Comparable < Money > , java . io . Serializable")
    );
}

#[test]
fn an_unfinished_import_keeps_the_path_it_has() {
    let paths = |source| {
        let read = super::read(source, false);
        let paths = read.imports.iter().map(|import| import.path.to_string());
        paths.collect::<Vec<_>>()
    };
    assert_eq!(paths("import"), [""]);
    assert_eq!(paths("import a."), ["a"]);
}

#[test]
fn an_annotation_list_with_a_target_keeps_what_follows() {
    assert_eq!(
        summary("package a\n\n@field:[A B]\nval y = 1\n\nfun g() = 1\n", true),
        ["const y line 3 exported literal", "function g line 6 exported"]
    );
    let read = super::read(
        "@file:[JvmName(\"U\") Suppress(\"x\")]\npackage a\n\nfun g() = 1\n",
        true,
    );
    assert_eq!(read.package_name, "a");
    assert_eq!(read.definitions.len(), 1);
}
