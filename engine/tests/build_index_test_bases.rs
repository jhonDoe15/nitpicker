use serde_json::{Value, json};
use std::path::Path;

mod index_support;
use index_support::{build, compile, scratch, set};

const BASE: (&str, &str) = (
    "lib/BaseServiceTest.java",
    "package lib;\n\n@Deprecated\npublic class BaseServiceTest {\n    protected int port;\n}\n",
);
const UNUSED: (&str, &str) = ("lib/ForgottenTest.java", "package lib; public class ForgottenTest {}");
const LOCAL: (&str, &str) = (
    "lib/LocalTest.java",
    "package lib; class LocalTest {} class LocalChildTest extends LocalTest {}",
);
const SUPPORT: (&str, &str) = ("lib/Support.java", "package lib; public class Support {}");
const USER: (&str, &str) = (
    "app/OrderTest.java",
    "package app; class OrderTest extends lib.BaseServiceTest {} class Other extends lib.Support {}",
);

fn bases(name: &str, order: [usize; 2]) -> Vec<Value> {
    let root = scratch(name);
    compile(&root, "lib", &[BASE, UNUSED, LOCAL, SUPPORT], &[]);
    compile(&root, "app", &[USER], &["lib"]);
    let requests = [
        json!({ "id": "lib", "published": false, "sets": [set(&root, "test", "lib")] }),
        json!({ "id": "app", "needs": ["lib"], "published": false, "sets": [set(&root, "test", "app")] }),
    ];
    let requests = order.map(|at| requests[at].clone());
    let built = build(
        &root,
        "inbox",
        &requests,
        &json!([{ "id": "lib" }, { "id": "app", "needs": ["lib"] }]),
    );
    let found = built.report["sharedTestBases"].as_array().expect("answers").clone();
    let _ = std::fs::remove_dir_all(root);
    found
}

#[test]
fn a_test_class_extended_in_another_module_is_a_base_in_any_order() {
    for (name, order) in [("bases-first", [0, 1]), ("bases-last", [1, 0])] {
        let found = bases(name, order);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(Path::new(found[0]["source"].as_str().expect("source")).ends_with("lib/BaseServiceTest.java"));
        assert_eq!(found[0]["line"], json!(4));
    }
}

#[test]
fn an_unknown_module_calls_no_class_a_base() {
    let root = scratch("bases-unknown");
    compile(&root, "lib", &[BASE], &[]);
    let requests = [json!({ "id": "lib", "published": false, "sets": [set(&root, "test", "lib")] })];
    let built = build(
        &root,
        "inbox",
        &requests,
        &json!([{ "id": "lib" }, { "id": "app", "needs": ["lib"] }]),
    );
    assert_eq!(built.report["sharedTestBases"], json!([]));
    let _ = std::fs::remove_dir_all(root);
}
