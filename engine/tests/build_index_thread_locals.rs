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
    let built = build(&root, "inbox", &requests, json!([{ "id": "lib" }, { "id": "app", "needs": ["lib"] }]));
    let found = built.report["boundedThreadLocals"].as_array().expect("answers").clone();
    let _ = std::fs::remove_dir_all(root);
    found
}

#[test]
fn a_field_of_a_class_made_only_in_initializers_is_bounded() {
    for (at, user) in ["static final Serializer JSON = new Json();", "static final Serializer[] ALL; static { ALL = new Serializer[] { new Json(), new Serializer() {} }; }"]
        .into_iter()
        .enumerate()
    {
        let found = bounded(&format!("bounded{at}"), user, false);
        assert_eq!(found.len(), 1, "{user}: {found:?}");
        assert!(Path::new(found[0]["source"].as_str().expect("source")).ends_with("lib/Serializer.java"));
        assert_eq!((&found[0]["first"], &found[0]["last"]), (&json!(3), &json!(3)));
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
        assert_eq!(bounded(&format!("unbounded{at}"), user, false), Vec::<Value>::new(), "{user}");
    }
    assert_eq!(bounded("published", "static final Serializer JSON = new Json();", true), Vec::<Value>::new());
}
