use serde_json::{Value, json};
use std::path::Path;

mod index_support;
use index_support::{build, compile, scratch, set};

const STORE: &str = "import java.nio.file.Path;
public class Store {
    private final Path base = Path.of(\"/srv\");
    public Path load(String name) {
        return base.resolve(name);
    }
}";
const STEREOTYPE: &str = "package org.springframework.stereotype;
import java.lang.annotation.*;
@Retention(RetentionPolicy.RUNTIME) public @interface Service {}";
const MAPPING: &str = "package org.springframework.web.bind.annotation;
import java.lang.annotation.*;
@Retention(RetentionPolicy.RUNTIME) public @interface GetMapping {}";

fn lines(name: &str, store: &str, users: &[(&str, &str)], published: bool) -> Vec<u64> {
    let root = scratch(&format!("fixed-paths-{name}"));
    let store = format!("package lib;\n{store}");
    compile(
        &root,
        "lib",
        &[
            ("lib/Store.java", &store),
            ("org/springframework/stereotype/Service.java", STEREOTYPE),
            ("org/springframework/web/bind/annotation/GetMapping.java", MAPPING),
        ],
        &[],
    );
    let users: Vec<(String, String)> = users
        .iter()
        .map(|(name, body)| (format!("app/{name}.java"), format!("package app; import lib.*; {body}")))
        .collect();
    let files: Vec<(&str, &str)> = users
        .iter()
        .map(|(name, text)| (name.as_str(), text.as_str()))
        .collect();
    compile(&root, "app", &files, &["lib"]);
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
    let found = built.report["fixedPaths"]
        .as_array()
        .expect("answers")
        .iter()
        .map(line)
        .collect();
    let _ = std::fs::remove_dir_all(root);
    found
}

fn line(row: &Value) -> u64 {
    assert!(Path::new(row["source"].as_str().expect("source")).ends_with("lib/Store.java"));
    row["line"].as_u64().expect("line")
}

fn called(name: &str, body: &str) -> Vec<u64> {
    lines(name, STORE, &[("App", &format!("class App {{ {body} }}"))], false)
}

#[test]
fn a_parameter_every_caller_fixes_is_settled() {
    let bodies = [
        "Object f() { return new Store().load(\"a.txt\"); }",
        "Object f(boolean b) { return new Store().load((b ? \"a\" : \"b\") + \".txt\"); }",
        "static final String NAME = \"a.txt\"; Object f() { return new Store().load(NAME); }",
        "Object f() { return new Store().load(System.getProperty(\"file\")); }",
        "Object f() { return g(\"a\"); } private Object g(String kind) { return new Store().load(kind + \".txt\"); }",
        "Object f() { return new Store().load(Names.CONFIG); } } class Names { static final String CONFIG = \"c\";",
        "java.util.function.Supplier<Object> f() { return () -> new Store().load(\"a\"); }",
    ];
    for (at, body) in bodies.into_iter().enumerate() {
        assert_eq!(called(&format!("fixed{at}"), body), [6], "{body}");
    }
}

#[test]
fn a_caller_that_may_pass_input_keeps_the_finding() {
    let bodies = [
        "",
        "public Object f(String name) { return new Store().load(name); }",
        "Object f() { return new Store().load(\"a\"); } public Object g(String name) { return new Store().load(name); }",
        "Object f(String[] all) { return new Store().load(all[0]); }",
        "Object f() { String name = read(); return new Store().load(name); } String read() { return \"\"; }",
        "Object f() { return g(\"a\"); } private Object g(String name) { name = read(); return new Store().load(name); } String read() { return \"\"; }",
        "static String NAME = \"a\"; Object f() { return new Store().load(NAME); }",
        "Object f() { return new Store().load(\"a\"); } java.util.function.Function<String, Object> g() { return new Store()::load; }",
        "Object f() { return new Store().load(\"a\"); } java.util.function.Function<String, Object> g() { return NAME -> new Store().load(NAME); } static final String NAME = \"a\";",
        "Object f() { return new Store().load(\"a\"); } static final String METHOD = \"load\";",
        "Object f(String n) { return n.isEmpty() ? null : f(n); } Object g(String n) { return new Store().load(n); } Object h(String n) { return g(n); }",
    ];
    for (at, body) in bodies.into_iter().enumerate() {
        assert_eq!(called(&format!("open{at}"), body), Vec::<u64>::new(), "{body}");
    }
    let caller = [("App", "class App { Object f() { return new Store().load(\"a\"); } }")];
    assert_eq!(lines("published", STORE, &caller, true), Vec::<u64>::new());
}

#[test]
fn a_second_caller_in_another_file_counts() {
    let fixed = ("App", "class App { Object f() { return new Store().load(\"a\"); } }");
    let open = (
        "Web",
        "public class Web { public Object g(String name) { return new Store().load(name); } }",
    );
    assert_eq!(lines("two-files", STORE, &[fixed, open], false), Vec::<u64>::new());
}

const BEAN: &str = "import java.nio.file.Path;
@org.springframework.stereotype.Service
public class Store implements Loads {
    public Path load(String name) {
        return Path.of(\"/srv\")
            .resolve(name);
    }
}
interface Loads {
    ROUTE Path load(String name);
}";

#[test]
fn a_method_a_framework_may_call_keeps_the_finding() {
    let caller = [("App", "class App { Object f() { return new Store().load(\"a\"); } }")];
    assert_eq!(lines("interface", &BEAN.replace("ROUTE ", ""), &caller, false), [6]);
    let routed = BEAN.replace("ROUTE", "@org.springframework.web.bind.annotation.GetMapping");
    assert_eq!(lines("routed", &routed, &caller, false), Vec::<u64>::new());
    let unknown = BEAN
        .replace("ROUTE ", "")
        .replace("implements Loads", "implements Loads, Runnable")
        .replace("}\ninterface", "    public void run() {}\n}\ninterface");
    assert_eq!(lines("outside", &unknown, &caller, false), Vec::<u64>::new());
}

#[test]
fn one_open_parameter_on_the_line_keeps_the_finding() {
    let store = "import java.io.File;
public class Store {
    public File load(String folder, String name) {
        return new File(folder, name);
    }
}";
    let fixed = [(
        "App",
        "class App { Object f() { return new Store().load(\"a\", \"b\"); } }",
    )];
    assert_eq!(lines("both", store, &fixed, false), [5]);
    let open = [(
        "App",
        "public class App { public Object f(String name) { return new Store().load(\"a\", name); } }",
    )];
    assert_eq!(lines("one-open", store, &open, false), Vec::<u64>::new());
}

#[test]
fn a_nested_class_that_hides_a_constant_holder_keeps_the_finding() {
    let holder = ("Cfg", "class Cfg { static final String DIR = \"c\"; }");
    let plain = "class App { Object f() { return new Store().load(Cfg.DIR); } }";
    assert_eq!(lines("holder", STORE, &[("App", plain), holder], false), [6]);
    let nested = "class App { Object f() { return new Store().load(Cfg.DIR); } static class Cfg { static final String DIR = System.lineSeparator(); } }";
    assert_eq!(
        lines("hidden-holder", STORE, &[("App", nested), holder], false),
        Vec::<u64>::new()
    );
    let inherited = "class App extends Base { Object f() { return new Store().load(Cfg.DIR); } } class Base { static class Cfg { static final String DIR = System.lineSeparator(); } }";
    assert_eq!(
        lines("inherited-holder", STORE, &[("App", inherited), holder], false),
        Vec::<u64>::new()
    );
}

#[test]
fn a_subclass_that_opens_the_method_keeps_the_finding() {
    let caller = ("App", "class App { Object f() { return new Store().load(\"a\"); } }");
    let plain = ("Web", "public class Web extends Store {}");
    assert_eq!(lines("subclass", STORE, &[caller, plain], false), [6]);
    let open = (
        "Web",
        "public class Web extends Store implements java.util.function.Function<String, java.nio.file.Path> { public java.nio.file.Path apply(String s) { return null; } }",
    );
    assert_eq!(lines("open-subclass", STORE, &[caller, open], false), Vec::<u64>::new());
}

#[test]
fn a_path_built_in_a_lambda_on_the_line_keeps_the_finding() {
    let store = "import java.nio.file.Path;
public class Store {
    private final Path base = Path.of(\"/srv\");
    public Path load(String kind, String name) {
        return java.util.Optional.of(base.resolve(kind)).map(found -> base.resolve(name)).orElse(null);
    }
}";
    let caller = (
        "App",
        "public class App { public Object f(String s) { return new Store().load(\"a\", s); } }",
    );
    assert_eq!(lines("lambda", store, &[caller], false), Vec::<u64>::new());
}
