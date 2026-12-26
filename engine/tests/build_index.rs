use serde_json::{Value, json};
use std::path::{Path, PathBuf};

mod index_support;
use index_support::{Built, compile, scratch, set};

const LIB: &[(&str, &str)] = &[
    (
        "lib/Greeter.java",
        "package lib; public interface Greeter { String greet(String name); }",
    ),
    (
        "lib/Base.java",
        "package lib; public class Base { public static final int LIMIT = 3; public String field; public void start() \
         {} public void unused() {} void quiet() {} }",
    ),
    (
        "lib/Reflected.java",
        "package lib; public class Reflected { private String secret; }",
    ),
];

const LIB_TEST: &[(&str, &str)] = &[(
    "lib/BaseTest.java",
    "package lib; public class BaseTest { void set(Base base) throws Exception { base.field = \"x\"; \
     Reflected.class.getDeclaredField(\"secret\"); } }",
)];

const APP: &[(&str, &str)] = &[(
    "app/Main.java",
    "package app; import lib.*; public class Main extends Base { @Override public void start() {} \
     int run() { Runnable later = () -> start(); later.run(); Greeter greeter = name -> name; \
     return Base.LIMIT + greeter.greet(field).length(); } void inherited(Main main) { main.unused(); } }",
)];

fn requests(root: &Path) -> Vec<Value> {
    vec![
        json!({ "id": "lib", "published": false, "sets": [set(root, "main", "lib"), set(root, "test", "libTest")] }),
        json!({ "id": "app", "needs": ["lib"], "published": true, "sets": [set(root, "main", "app")] }),
    ]
}

fn build(root: &Path, name: &str, requests: &[Value]) -> Built {
    index_support::build(
        root,
        name,
        requests,
        &json!([{ "id": "lib" }, { "id": "app", "needs": ["lib"] }]),
    )
}

fn fixture(name: &str) -> PathBuf {
    let root = scratch(name);
    compile(&root, "lib", LIB, &[]);
    compile(&root, "libTest", LIB_TEST, &["lib"]);
    compile(&root, "app", APP, &["lib"]);
    root
}

#[test]
fn answers_who_uses_what_over_the_whole_build() {
    let root = fixture("answers");
    let built = build(&root, "inbox", &requests(&root));
    let field = built.answer("lib/Base#field:Ljava/lang/String;");
    assert_eq!(
        field["users"],
        json!(["Read Main app/Main#run", "Write Test lib/BaseTest#set"])
    );
    assert_eq!(
        built.answer("lib/Base#unused()V")["users"],
        json!(["Call Main app/Main#inherited"])
    );
    let start = built.answer("lib/Base#start()V");
    assert_eq!(
        (&start["overriders"], &start["users"]),
        (&json!(["app/Main#start()V"]), &json!([]))
    );
    assert_eq!(
        built.answer("app/Main#start()V")["overrides"],
        json!(["lib/Base#start()V"])
    );
    assert_eq!(
        built.answer("app/Main#start()V")["users"],
        json!(["Call Main app/Main#run"])
    );
    assert_eq!(
        built.answer("lib/Base#LIMIT:I")["users"]["unknown"],
        "a compile-time constant is copied into its readers"
    );
    assert_eq!(built.answer("lib/Base")["subtypes"], json!(["app/Main"]));
    let greeter = built.answer("lib/Greeter");
    assert!(
        greeter["users"]
            .as_array()
            .expect("users")
            .contains(&json!("Lambda Main app/Main#run")),
        "{greeter}"
    );
    let secret = built.answer("lib/Reflected#secret:Ljava/lang/String;");
    assert_eq!((&secret["users"], &secret["named"]), (&json!([]), &json!(true)));
    assert_eq!(built.answer("lib/Base#unused()V")["published"], json!(true));
    assert_eq!(built.answer("lib/Base#quiet()V")["published"], json!(false));
    assert_eq!(built.answer("app/Main")["published"], json!(true));
    let modules = built.report["modules"].as_array().expect("modules");
    assert!(
        modules
            .iter()
            .all(|module| module["unknown"].is_null() && module["bytes"]["references"].as_u64() > Some(0))
    );
    let reversed: Vec<Value> = requests(&root).into_iter().rev().collect();
    assert_eq!(build(&root, "reversed", &reversed).answers, built.answers);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_missing_or_partial_module_makes_what_it_can_see_unknown() {
    let root = fixture("missing");
    let only_lib = build(&root, "without-app", &requests(&root)[..1]);
    assert_eq!(
        only_lib.answer("lib/Base#unused()V")["users"]["unknown"],
        "module app is not in the index"
    );
    let only_app = build(&root, "without-lib", &requests(&root)[1..]);
    assert_eq!(only_app.answer("app/Main#run()I")["users"], json!([]));
    std::fs::write(root.join("app/src/app/Broken.java"), "package app; class Broken {}").expect("source");
    let partial = build(&root, "partial", &requests(&root));
    assert_eq!(
        partial.answer("lib/Base#unused()V")["users"]["unknown"],
        "module app is not whole"
    );
    assert_eq!(
        partial.answer("app/Main#run()I")["users"]["unknown"],
        "module app is not whole"
    );
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_source_that_declares_nothing_leaves_its_module_whole() {
    let root = fixture("codeless");
    let sources = root.join("app/src/app");
    for (name, text) in [
        ("Empty.java", ""),
        ("Commented.java", "package app;\n// class Commented {}\n"),
        ("Old.kt", "/* class Old */\n"),
    ] {
        std::fs::write(sources.join(name), text).expect("source");
    }
    let whole = build(&root, "whole", &requests(&root));
    assert_eq!(
        whole.answer("lib/Base#unused()V")["users"],
        json!(["Call Main app/Main#inherited"])
    );
    std::fs::write(sources.join("Skipped.kt"), "class Skipped").expect("source");
    let partial = build(&root, "not-whole", &requests(&root));
    assert_eq!(
        partial.answer("lib/Base#unused()V")["users"]["unknown"],
        "module app is not whole"
    );
    let _ = std::fs::remove_dir_all(root);
}
