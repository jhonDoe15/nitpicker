use serde_json::{Value, json};
use std::path::Path;

mod index_support;
use index_support::{build, compile, scratch, set};

const BASE: (&str, &str) = (
    "lib/Serializer.java",
    "package lib;\npublic abstract class Serializer {\n    private final ThreadLocal<String> context = new ThreadLocal<>();\n}\n",
);
const JSON: (&str, &str) = ("lib/Json.java", "package lib; public class Json extends Serializer {}");

fn bounded(name: &str, user: &str, published: bool) -> Vec<Value> {
    let root = scratch(name);
    compile(&root, "lib", &[BASE, JSON], &[]);
    let user = format!("package app; import lib.*; public class Registry {{ {user} }}");
    compile(&root, "app", &[("app/Registry.java", &user)], &["lib"]);
    let requests = [
        json!({ "id": "lib", "published": published, "sets": [set(&root, "main", "lib")] }),
        json!({ "id": "app", "needs": ["lib"], "published": false, "sets": [set(&root, "main", "app")] }),
    ];
    let built = build(
        &root,
        "inbox",
        &requests,
        &json!([{ "id": "lib" }, { "id": "app", "needs": ["lib"] }]),
    );
    let found = built.report["boundedThreadLocals"].as_array().expect("answers").clone();
    let _ = std::fs::remove_dir_all(root);
    found
}

#[test]
fn a_field_of_a_class_made_only_in_initializers_is_bounded() {
    for (at, user) in [
        "static final Serializer JSON = new Json();",
        "static final Serializer[] ALL; static { ALL = new Serializer[] { new Json(), new Serializer() {} }; }",
    ]
    .into_iter()
    .enumerate()
    {
        let found = bounded(&format!("bounded{at}"), user, false);
        assert_eq!(found.len(), 1, "{user}: {found:?}");
        assert!(Path::new(found[0]["source"].as_str().expect("source")).ends_with("lib/Serializer.java"));
        assert_eq!(found[0]["line"], json!(3));
    }
}

#[test]
fn instances_made_per_call_or_out_of_sight_keep_the_finding() {
    let users = [
        "Serializer each() { return new Json(); }",
        "static final Serializer ONE = new Json(); Serializer each() { return new Json(); }",
        "static final java.util.function.Supplier<Serializer> EACH = Json::new;",
        "static final java.util.function.Supplier<Serializer> EACH = () -> new Json();",
        "static final Serializer ONE = new Json(); static final Class<?> KIND = Json.class;",
        "static final Serializer ONE = new Json(); static final String NAME = \"lib.Json\";",
        "",
    ];
    for (at, user) in users.into_iter().enumerate() {
        assert_eq!(
            bounded(&format!("unbounded{at}"), user, false),
            Vec::<Value>::new(),
            "{user}"
        );
    }
    assert_eq!(
        bounded("published", "static final Serializer JSON = new Json();", true),
        Vec::<Value>::new()
    );
}

fn own(name: &str, members: &str) -> usize {
    let root = scratch(name);
    let source = format!("package lib;\npublic class Own {{\n{members}\n}}\n");
    compile(&root, "lib", &[("lib/Own.java", &source)], &[]);
    let requests = [json!({ "id": "lib", "published": false, "sets": [set(&root, "main", "lib")] })];
    let built = build(&root, "inbox", &requests, &json!([{ "id": "lib" }]));
    let found = built.report["boundedThreadLocals"].as_array().expect("answers").len();
    let _ = std::fs::remove_dir_all(root);
    found
}

#[test]
fn what_a_class_does_with_itself_keeps_the_finding() {
    let field = "private final ThreadLocal<String> context = new ThreadLocal<>();";
    let once = "static final Own ONE = new Own();";
    assert_eq!(own("own-bounded", &format!("{field}\n{once}")), 1);
    let members = [
        format!("{field}\nstatic final java.util.function.Supplier<Own> EACH = Own::new;"),
        format!("{field}\n{once}\nstatic final Class<Own> KIND = Own.class;"),
        format!(
            "private ThreadLocal<String> context = new ThreadLocal<>();\n{once}\nvoid reset() {{ context = new ThreadLocal<>(); }}"
        ),
    ];
    for (at, members) in members.iter().enumerate() {
        assert_eq!(own(&format!("own{at}"), members), 0, "{members}");
    }
}

#[test]
fn a_class_of_the_same_name_in_an_annotation_type_is_another_class() {
    let root = scratch("annotation-nested");
    let field = "final ThreadLocal<String> context = new ThreadLocal<>();";
    let source = format!(
        "package lib;\npublic class Own {{ static {{ new Held(); }} }}\nclass Held {{\n{field}\n}}\n@interface Marker {{\nclass Held {{\n{field}\nstatic Held make() {{ return new Held(); }}\n}}\n}}\n"
    );
    compile(&root, "lib", &[("lib/Own.java", &source)], &[]);
    let requests = [json!({ "id": "lib", "published": false, "sets": [set(&root, "main", "lib")] })];
    let built = build(&root, "inbox", &requests, &json!([{ "id": "lib" }]));
    let lines: Vec<&Value> = built.report["boundedThreadLocals"]
        .as_array()
        .expect("answers")
        .iter()
        .map(|found| &found["line"])
        .collect();
    assert_eq!(lines, [&json!(4)]);
    let _ = std::fs::remove_dir_all(root);
}
