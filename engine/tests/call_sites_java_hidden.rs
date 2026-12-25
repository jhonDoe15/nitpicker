use serde_json::{Value, json};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static RUNS: AtomicUsize = AtomicUsize::new(0);

fn facts(source: &str, other: Option<&[u8]>) -> Value {
    let run = RUNS.fetch_add(1, Ordering::Relaxed);
    let work = std::env::temp_dir().join(format!(
        "nitpicker-engine-call-hidden-java-{}-{run}",
        std::process::id()
    ));
    std::fs::create_dir_all(&work).expect("folder");
    std::fs::write(work.join("A.java"), source).expect("source");
    std::fs::write(work.join("files.txt"), "A.java").expect("list");
    let out = work.join("calls.json");
    let mut command = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    command.args(["call-sites", "--language", "java", "--out"]).arg(&out);
    command
        .arg("--project")
        .arg(&work)
        .arg("--files")
        .arg(work.join("files.txt"));
    if let Some(bytes) = other {
        std::fs::write(work.join("names.properties"), bytes).expect("other");
        std::fs::write(work.join("other.txt"), "names.properties").expect("list");
        command.arg("--other").arg(work.join("other.txt"));
    }
    assert!(command.status().expect("engine runs").success());
    let facts = serde_json::from_str(&std::fs::read_to_string(&out).expect("output")).expect("json");
    std::fs::remove_dir_all(&work).expect("clean up");
    facts
}

fn function<'v>(facts: &'v Value, name: &str) -> &'v Value {
    let found = facts["functions"]
        .as_array()
        .expect("functions")
        .iter()
        .find(|found| found["name"] == name);
    found.unwrap_or_else(|| panic!("no function {name}: {facts:#}"))
}

fn each(facts: &Value, name: &str, key: &str) -> Vec<Value> {
    let calls = function(facts, name)["calls"].as_array().expect("calls");
    calls.iter().map(|call| call[key].clone()).collect()
}

#[test]
fn a_record_pattern_calls_the_accessor() {
    let source = "class A {\n\
                  record P(int x) { public int x() { return x; } }\n\
                  int f(Object o) { if (o instanceof P(var a)) return a; return new P(1).x(); }\n}\n";
    let facts = facts(source, None);
    assert_ne!(function(&facts, "A.P.x")["incomplete"], Value::Null);
}

#[test]
fn a_switch_arm_and_a_lambda_keep_or_drop_the_result_as_java_does() {
    let source = "class A {\n\
                  private boolean one() { return true; }\n\
                  boolean f(int k) { return switch (k) { case 0 -> one(); default -> false; }; }\n\
                  void g() { Runnable r = () -> one(); java.util.function.BooleanSupplier s = () -> one(); }\n}\n";
    let uses = each(&facts(source, None), "A.one", "uses");
    assert_eq!(
        uses,
        [
            json!([{ "kind": "returned" }]),
            json!([]),
            json!([{ "kind": "returned" }])
        ]
    );
}

#[test]
fn only_real_constants_are_constants() {
    let source = "class A {\n\
                  enum C { RED, BLUE; static C current = RED; C next; }\n\
                  static final String K = \"outer\";\n\
                  private static void take(Object value) {}\n\
                  void f(C RED, C in, Object o) {\n\
                    take(RED); take(C.current); take(in.next); take(C.BLUE);\n\
                    if (o instanceof String K) take(K);\n\
                  }\n}\n";
    let args = each(&facts(source, None), "A.take", "args");
    let opaque = json!([{ "kind": "opaque" }]);
    assert_eq!(args[..3], [opaque.clone(), opaque.clone(), opaque.clone()]);
    assert_eq!(args[3], json!([{ "kind": "constant", "value": "C.BLUE" }]));
    assert_eq!(args[4], opaque);
}

#[test]
fn handlers_are_read_where_java_applies_them() {
    let source = "class A {\n\
                  private static AutoCloseable open() { return null; }\n\
                  private static int one() { return 1; }\n\
                  void a() throws Exception { try (AutoCloseable r = open()) {} catch (Exception e) {} }\n\
                  void b() { try { one(); } finally { return; } }\n\
                  int c(boolean x) { try { if (x) one(); } catch (RuntimeException e) {} return 0; }\n\
                  void d() { try { new Object() { int f = one(); }; } catch (RuntimeException e) {} }\n}\n";
    let facts = facts(source, None);
    let handled =
        |only: bool, other: bool| json!({ "only": only, "substitute": null, "rethrows": false, "other": other });
    assert_eq!(each(&facts, "A.open", "catch"), [handled(false, false)]);
    assert_eq!(
        each(&facts, "A.one", "catch"),
        [handled(true, true), handled(false, false), handled(true, false)]
    );
}

#[test]
fn a_future_has_no_catch_and_other_files_need_not_be_utf8() {
    let source = "import java.util.concurrent.CompletableFuture;\n\
                  class A {\n\
                  private static java.util.concurrent.CompletableFuture<String> later() { return null; }\n\
                  private static void named() {}\n\
                  void f() { try { later(); } catch (RuntimeException e) {} }\n}\n";
    let facts = facts(source, Some(b"caf\xe9=named\n"));
    assert_eq!(function(&facts, "A.later")["asynchronous"], true);
    assert_eq!(each(&facts, "A.later", "catch"), [Value::Null]);
    assert_eq!(function(&facts, "A.named")["incomplete"], "named in another file");
}

fn reason(facts: &Value, name: &str) -> String {
    function(facts, name)["incomplete"]
        .as_str()
        .unwrap_or("complete")
        .to_string()
}

#[test]
fn a_project_interface_method_holds_the_calls_to_all_its_implementations() {
    let source = "interface Store { String load(int id); }\n\
                  class Db implements Store { @Override public String load(int id) { return \"\"; } }\n\
                  class Cache implements Store { public String load(int key) { return \"\"; } }\n\
                  class Use { void f(Store s, Db d) {\n\
                  s.load(1);\n\
                  d.load(2);\n\
                  new Cache().load(3);\n\
                  } }\n";
    let facts = facts(source, None);
    assert_eq!(reason(&facts, "Store.load"), "complete");
    assert_eq!(each(&facts, "Store.load", "line"), [json!(5), json!(6), json!(7)]);
    for joined in ["Db.load", "Cache.load"] {
        assert_eq!(reason(&facts, joined), "judged with the method it implements");
        assert_eq!(each(&facts, joined, "line"), Vec::<Value>::new());
    }
}

#[test]
fn a_family_the_framework_or_a_library_may_call_stays_unknown() {
    let source = "interface Job { void run(); }\n\
                  class Timed implements Job { @Scheduled public void run() {} }\n\
                  interface Text { String toString(); }\n\
                  interface Task extends Runnable { void run(); }\n\
                  interface Sink { void put(int x); }\n\
                  class Both implements Sink { public void put(int x) {} public void put(long x) {} }\n\
                  class Plain { @Override public void missing() {} }\n";
    let facts = facts(source, None);
    assert_eq!(reason(&facts, "Job.run"), "annotated");
    assert_eq!(reason(&facts, "Timed.run"), "annotated");
    assert_eq!(reason(&facts, "Task.run"), "overrides");
    assert_eq!(reason(&facts, "Text.toString"), "overrides");
    assert_eq!(reason(&facts, "Sink.put"), "complete");
    assert_eq!(reason(&facts, "Plain.missing"), "overrides");
}

#[test]
fn a_service_annotation_alone_adds_no_caller() {
    let source = "@Service class Orders { void place() {} public void close() {} }\n\
                  @Entity class Pet { void addVisit() {} public String getName() { return \"\"; } }\n\
                  @Path(\"/x\") class Api { public void list() {} }\n";
    let facts = facts(source, None);
    assert_eq!(reason(&facts, "Orders.place"), "complete");
    assert_eq!(reason(&facts, "Orders.close"), "called by a framework or tool");
    assert_eq!(reason(&facts, "Pet.addVisit"), "complete");
    assert_eq!(reason(&facts, "Pet.getName"), "bean accessor");
    assert_eq!(reason(&facts, "Api.list"), "called by a framework or tool");
}

#[test]
fn generated_accessors_and_overloads_are_not_taken_for_written_methods() {
    let source = "interface Priced { int price(); }\n\
                  record Item(int price) implements Priced {}\n\
                  class Fee implements Priced { public int price() { return 1; } }\n\
                  class A { void f(int a) {} }\n\
                  class B extends A { void f(String s) {} }\n\
                  interface Box<T> { void put(T value); }\n\
                  class Text implements Box<String> { public void put(String value) {} }\n\
                  class Use { void g(B b) { b.f(\"x\"); } }\n";
    let facts = facts(source, None);
    assert_eq!(reason(&facts, "Priced.price"), "implemented by a generated method");
    assert_eq!(reason(&facts, "Fee.price"), "implemented by a generated method");
    assert_eq!(reason(&facts, "A.f"), "complete");
    assert_eq!(each(&facts, "A.f", "line"), Vec::<Value>::new());
    assert_eq!(each(&facts, "B.f", "line"), [json!(8)]);
    assert_eq!(reason(&facts, "Text.put"), "judged with the method it implements");
}

#[test]
fn methods_a_framework_finds_by_shape_stay_unknown() {
    let source = "@Entity class Pet { protected String getName() { return \"\"; } void setName(String n) {} }\n\
                  class Order { void afterUnmarshal(Object u, Object parent) {} }\n\
                  @Mapper interface Pets { String toDto(String s); default String format(int d) { return \"\"; } }\n";
    let facts = facts(source, None);
    assert_eq!(reason(&facts, "Pet.getName"), "bean accessor");
    assert_eq!(reason(&facts, "Pet.setName"), "bean accessor");
    assert_eq!(reason(&facts, "Order.afterUnmarshal"), "called by a framework or tool");
    assert_eq!(reason(&facts, "Pets.format"), "called by a framework or tool");
    assert_eq!(reason(&facts, "Pets.toDto"), "complete");
}
