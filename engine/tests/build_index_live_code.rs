//! Code that is used in a way one class file does not show must never be answered as used by nobody.
use serde_json::{Value, json};
use std::path::PathBuf;

mod index_support;
use index_support::{Built, build, compile, scratch, set};

const SHAPES: &[(&str, &str)] = &[
    ("p/G.java", "package p; public interface G<T> { void accept(T t); }"),
    (
        "p/Impl.java",
        "package p; class Impl implements G<String> { public void accept(String s) {} }",
    ),
    ("p/Hidden.java", "package p; class Hidden { public void hello() {} }"),
    ("p/Pub.java", "package p; public class Pub extends Hidden {}"),
    (
        "p/I.java",
        "package p; public interface I { void m(); default void n() {} }",
    ),
    (
        "p/B.java",
        "package p; public class B { public void m() {} public void n() {} }",
    ),
    ("p/C.java", "package p; public class C extends B implements I {}"),
    (
        "p/K.java",
        "package p; public class K { public static final int N = 1; }",
    ),
    ("p/Local.java", "package p; public class Local {}"),
    ("p/Gone.java", "package p; public class Gone {}"),
    (
        "p/Outer.java",
        "package p; public class Outer<T> { public class In {} }",
    ),
    ("p/A.java", "package p; public @interface A { String name(); }"),
    (
        "p/T.java",
        "package p; import java.lang.annotation.*; @Retention(RetentionPolicy.RUNTIME) @Target(ElementType.TYPE_USE) \
         public @interface T {}",
    ),
    (
        "p/Guard.java",
        "package p; public class Guard { public void check() {} }",
    ),
    (
        "p/Task.java",
        "package p; public class Task implements Runnable { public void run() {} public void other() {} }",
    ),
    (
        "p/Main.java",
        "package p; import java.util.*; @A(name = \"@guard.check()\") public class Main { List<@T String> names; \
         List<Outer<String>.In> ins; void go(G<String> g, I i) { g.accept(\"x\"); new Pub().hello(); i.m(); \
         new C().n(); switch (1) { case K.N -> {} default -> {} } Local local = null; } }",
    ),
];

fn module(root: &std::path::Path, id: &str, name: &str) -> Value {
    json!({ "id": id, "published": false, "sets": [set(root, "main", name)] })
}

fn built(name: &str) -> (PathBuf, Built) {
    let root = scratch(name);
    compile(&root, "shapes", SHAPES, &[]);
    let built = build(&root, "inbox", &[module(&root, "m", "shapes")], &json!([{ "id": "m" }]));
    (root, built)
}

fn used(built: &Built, symbol: &str) -> bool {
    let users = &built.answer(symbol)["users"];
    users["unknown"].is_string() || users.as_array().is_some_and(|users| !users.is_empty())
}

#[test]
fn indirect_uses_are_never_nobody() {
    let (root, built) = built("shapes");
    for symbol in [
        "p/Impl#accept(Ljava/lang/String;)V",
        "p/Hidden#hello()V",
        "p/B#m()V",
        "p/B#n()V",
        "p/K",
        "p/Local",
        "p/Outer$In",
        "p/A#name()Ljava/lang/String;",
        "p/T",
        "p/Guard#check()V",
        "p/Task#run()V",
    ] {
        assert!(
            used(&built, symbol) || built.answer(symbol)["named"] == json!(true),
            "{symbol}: {}",
            built.answer(symbol)
        );
    }
    assert!(!used(&built, "p/Gone"), "{}", built.answer("p/Gone"));
    assert_eq!(built.answer("p/B#m()V")["overrides"], json!(["p/I#m()V"]));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_folder_that_is_not_there_or_a_module_sent_twice_is_not_whole() {
    let (root, _) = built("broken");
    let mut absent = module(&root, "m", "shapes");
    absent["sets"][0]["classes"] = json!([root.join("nowhere")]);
    let twice = [module(&root, "m", "shapes"), module(&root, "m", "shapes")];
    for (name, requests) in [("absent", vec![absent]), ("twice", twice.to_vec())] {
        let answered = build(&root, name, &requests, &json!([{ "id": "m" }]));
        assert_eq!(
            answered.report["modules"][0]["unknown"], "module m is not whole",
            "{name}"
        );
    }
    let _ = std::fs::remove_dir_all(root);
}
