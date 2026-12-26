use serde_json::{Value, json};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static RUNS: AtomicUsize = AtomicUsize::new(0);

fn facts_with(files: &[(&str, &str)], options: &[(&str, &str)]) -> Value {
    let run = RUNS.fetch_add(1, Ordering::Relaxed);
    let work = std::env::temp_dir().join(format!("nitpicker-engine-call-sites-java-{}-{run}", std::process::id()));
    let project = work.join("project");
    for (file, text) in files {
        let path = project.join(file);
        std::fs::create_dir_all(path.parent().expect("folder")).expect("folder");
        std::fs::write(path, text).expect("source");
    }
    let names: Vec<&str> = files
        .iter()
        .map(|(file, _)| *file)
        .filter(|file| file.ends_with(".java"))
        .collect();
    let list = work.join("files.txt");
    std::fs::write(&list, names.join("\n")).expect("file list");
    let out = work.join("calls.json");
    let mut command = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    command.args(["call-sites", "--language", "java", "--out"]).arg(&out);
    command.arg("--project").arg(&project).arg("--files").arg(&list);
    for (flag, text) in options {
        let file = work.join(flag.trim_start_matches('-'));
        std::fs::write(&file, text).expect("option");
        command.arg(flag).arg(file);
    }
    assert!(command.status().expect("engine runs").success());
    let facts = serde_json::from_str(&std::fs::read_to_string(&out).expect("output")).expect("json");
    std::fs::remove_dir_all(&work).expect("clean up");
    facts
}

fn facts(files: &[(&str, &str)]) -> Value {
    facts_with(files, &[])
}

fn function<'v>(facts: &'v Value, name: &str) -> &'v Value {
    let found = facts["functions"]
        .as_array()
        .expect("functions")
        .iter()
        .find(|found| found["name"] == name);
    found.unwrap_or_else(|| panic!("no function {name}: {facts:#}"))
}

fn reason(facts: &Value, name: &str) -> String {
    function(facts, name)["incomplete"]
        .as_str()
        .unwrap_or("complete")
        .to_string()
}

#[test]
fn gives_the_constants_and_derived_values_each_call_passes() {
    let facts = facts(&[
        (
            "a/A.java",
            "package a;\n\
             import b.B;\n\
             class A {\n\
               private int offset(int start, String name, B.Mode mode) { return start; }\n\
               int run(Order order) {\n\
                 offset(0, \"x\", B.Mode.FAST);\n\
                 offset(B.LIMIT, order.id, null);\n\
                 return offset(order.count(), order.getName(), B.mode(order));\n\
               }\n\
               static class Order { String id; int count() { return 1; } String getName() { return id; } }\n\
             }\n",
        ),
        (
            "b/B.java",
            "package b;\n\
             public class B {\n\
               public static final int LIMIT = -5;\n\
               public enum Mode { FAST, SLOW }\n\
               public static Mode mode(Object any) { return Mode.FAST; }\n\
             }\n",
        ),
    ]);
    let offset = function(&facts, "A.offset");
    assert_eq!(offset["incomplete"], Value::Null, "{offset:#}");
    let calls = offset["calls"].as_array().expect("calls");
    let constant = |value: &str| json!({ "kind": "constant", "value": value });
    let opaque = json!({ "kind": "opaque" });
    assert_eq!(
        calls[0]["args"],
        json!([constant("0"), constant("\"x\""), constant("Mode.FAST")])
    );
    assert_eq!(calls[1]["args"], json!([constant("-5"), opaque, constant("null")]));
    assert_eq!(calls[2]["args"][0], opaque);
    assert_eq!(calls[2]["args"][1], opaque);
    assert_eq!(calls[0]["caller"], "A.run");
}

#[test]
fn says_what_each_caller_does_with_the_result() {
    let facts = facts(&[(
        "a/A.java",
        "package a;\n\
         class A {\n\
           private String load() { return \"\"; }\n\
           String run(java.util.List<String> names) {\n\
             load();\n\
             if (load() == null) {}\n\
             load().length();\n\
             names.add(load());\n\
             String kept = load();\n\
             kept.isEmpty();\n\
             return load();\n\
           }\n\
         }\n",
    )]);
    let calls = function(&facts, "A.load")["calls"].as_array().expect("calls").clone();
    let uses: Vec<Value> = calls.iter().map(|call| call["uses"].clone()).collect();
    assert_eq!(uses[0], json!([]));
    assert_eq!(uses[1], json!([{ "kind": "check", "against": "null" }]));
    assert_eq!(
        uses[2],
        json!([{ "kind": "method", "name": "length", "constants": [] }])
    );
    assert_eq!(uses[3][0]["kind"], "passed");
    assert_eq!(uses[3][0]["into"], "add");
    assert_eq!(
        uses[4],
        json!([{ "kind": "method", "name": "isEmpty", "constants": [] }])
    );
    assert_eq!(uses[5], json!([{ "kind": "returned" }]));
}

#[test]
fn says_what_a_handler_around_the_call_does() {
    let facts = facts(&[(
        "a/A.java",
        "package a;\n\
         class A {\n\
           private java.util.List<String> load() { return null; }\n\
           java.util.List<String> run() {\n\
             try { return load(); } catch (RuntimeException e) { return java.util.List.of(); }\n\
           }\n\
           void again() {\n\
             try { load(); } catch (RuntimeException e) { throw e; } finally { run(); }\n\
           }\n\
         }\n",
    )]);
    let calls = function(&facts, "A.load")["calls"].as_array().expect("calls").clone();
    assert_eq!(
        calls[0]["catch"],
        json!({ "only": true, "substitute": null, "rethrows": false, "other": true })
    );
    assert_eq!(
        calls[1]["catch"],
        json!({ "only": true, "substitute": null, "rethrows": true, "other": false })
    );
}

#[test]
fn refuses_methods_whose_callers_cannot_all_be_seen() {
    let facts = facts(&[
        (
            "a/A.java",
            "package a;\n\
             class A extends Base implements Runnable {\n\
               public void run() {}\n\
               @Override public String toString() { return \"\"; }\n\
               @Inject private void injected() {}\n\
               private void byName() {}\n\
               private void byReference() {}\n\
               private void lost(String x) {}\n\
               private void lost(Integer x) {}\n\
               public String getName() { return \"\"; }\n\
               public static void main(String[] args) {}\n\
               void overridden() {}\n\
               private void plain() {}\n\
               void go(Object any) {\n\
                 String name = \"byName\";\n\
                 Runnable r = this::byReference;\n\
                 lost(missing());\n\
                 plain();\n\
               }\n\
             }\n\
             class Sub extends A { @Override void overridden() {} }\n",
        ),
        ("a/Base.java", "package a;\nclass Base {}\n"),
    ]);
    assert_eq!(reason(&facts, "A.run"), "overrides");
    assert_eq!(reason(&facts, "A.toString"), "overrides");
    assert_eq!(reason(&facts, "A.injected"), "annotated");
    assert_eq!(reason(&facts, "A.byName"), "named in a string");
    assert_eq!(reason(&facts, "A.byReference"), "used as a value");
    assert_eq!(reason(&facts, "A.lost"), "a call to it does not resolve");
    assert_eq!(reason(&facts, "A.getName"), "bean accessor");
    assert_eq!(reason(&facts, "A.main"), "called by a framework or tool");
    assert_eq!(reason(&facts, "A.overridden"), "complete");
    assert_eq!(reason(&facts, "Sub.overridden"), "judged with the method it implements");
    assert_eq!(reason(&facts, "A.plain"), "complete");
}

#[test]
fn sees_an_interface_a_subclass_adds() {
    let facts = facts(&[(
        "a/A.java",
        "package a;\n\
         interface Greets { void greet(); }\n\
         class Base { public void greet() {} }\n\
         class Sub extends Base implements Greets {}\n",
    )]);
    assert_eq!(reason(&facts, "Greets.greet"), "complete");
    assert_eq!(reason(&facts, "Base.greet"), "judged with the method it implements");
}

#[test]
fn published_and_unread_sources_leave_callers_unknown() {
    let files = [
        (
            "a/A.java",
            "package a;\npublic class A {\n  public static void api() {}\n\
               static void hidden() {}\n  static void xml() {}\n}\n",
        ),
        ("a/beans.xml", "<bean factory-method=\"xml\"/>"),
    ];
    let facts = facts_with(&files, &[("--published", "a/A.java"), ("--other", "a/beans.xml")]);
    assert_eq!(reason(&facts, "A.api"), "published");
    assert_eq!(reason(&facts, "A.hidden"), "complete");
    assert_eq!(reason(&facts, "A.xml"), "named in another file");
    let broken = facts_with(
        &[
            ("a/A.java", "package a;\nclass A { static void f() {} }\n"),
            ("a/B.java", "class B { void g() { A.f( }"),
        ],
        &[],
    );
    assert_eq!(reason(&broken, "A.f"), "named by a file that was not read");
    assert_eq!(broken["handBacks"][0]["file"], "a/B.java");
}

#[test]
fn lists_library_members_called_and_built() {
    let facts = facts(&[(
        "a/A.java",
        "package a;\n\
         class A {\n\
           void run() {\n\
             new java.util.ArrayList<String>().add(\"x\");\n\
             String.valueOf(1);\n\
           }\n\
         }\n",
    )]);
    let library = facts["library"].as_array().expect("library");
    let listed: Vec<(String, bool)> = library
        .iter()
        .map(|call| {
            (
                format!(
                    "{}.{}",
                    call["package"].as_str().unwrap_or(""),
                    call["member"].as_str().unwrap_or("")
                ),
                call["constructs"] == true,
            )
        })
        .collect();
    assert!(
        listed.contains(&("java.util.ArrayList".to_string(), true)),
        "{listed:?}"
    );
    assert!(
        listed.contains(&("java.lang.String.valueOf".to_string(), false)),
        "{listed:?}"
    );
}
