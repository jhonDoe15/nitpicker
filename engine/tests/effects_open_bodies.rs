use serde_json::{Value, json};
use std::path::Path;
use std::process::Command;

mod index_support;
use index_support::{build, compile, scratch, set};

const TOTALS: &str = "package app;\nimport lib.RateClient;\npublic class Totals {\n    RateClient rates;\n    \
    int sum(int[] ids) {\n        int total = 0;\n        for (int id : ids) {\n            \
    total += rates.findRate(id);\n        }\n        return total;\n    }\n}\n";

fn client(header: &str, members: &str) -> String {
    format!("package lib;\nimport java.util.*;\nimport java.util.function.*;\n{header} {{\n{members}\n}}\n")
}

fn effects(root: &Path) -> Vec<Value> {
    let folder = |name: &str| root.join(name).join("classes");
    let output = |name: &str| root.join(format!("{name}-effects.json"));
    let modules = json!([
        { "id": "lib", "main": [folder("lib")], "classpath": [], "dependency": [], "output": output("lib") },
        { "id": "app", "main": [folder("app")], "classpath": [folder("lib")], "dependency": [folder("lib")],
          "output": output("app") },
    ]);
    let request = root.join("request.json");
    std::fs::write(&request, json!({ "modules": modules }).to_string()).expect("request");
    let binary = env!("CARGO_BIN_EXE_nitpicker-engine");
    let run = Command::new(binary)
        .arg("effects")
        .arg(&request)
        .output()
        .expect("engine runs");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let report: Value = serde_json::from_str(&std::fs::read_to_string(output("app")).expect("report")).expect("json");
    report["covered"].as_array().expect("covered").clone()
}

fn covered(name: &str, lib: &str) -> Vec<Value> {
    let root = scratch(&format!("open-{name}"));
    compile(&root, "lib", &[("lib/RateClient.java", lib)], &[]);
    compile(&root, "app", &[("app/Totals.java", TOTALS)], &["lib"]);
    let found = effects(&root);
    let _ = std::fs::remove_dir_all(root);
    found
}

#[test]
fn a_client_of_another_module_that_works_in_memory_asks_who_overrides_it() {
    let bodies = [
        "public int findRate(int id) { return id * 2; }",
        "private final Map<Integer, Integer> known = new HashMap<>();\n\
         public int findRate(int id) { return known.getOrDefault(id, 0); }",
        "private final Map<Integer, Integer> known = new HashMap<>();\n\
         public int findRate(int id) { return known.computeIfAbsent(id, key -> key * 2); }",
        "private static final List<Integer> KNOWN = List.of(1, 2);\n\
         public int findRate(int id) { return KNOWN.stream().filter(rate -> rate > id).findFirst().orElse(0); }",
        "public int findRate(int id) { java.util.stream.Stream<Integer> rates = List.of(1).stream();\n\
         for (int at = 0; at < id; at++) { rates = rates.filter(rate -> rate > 0); } return (int) rates.count(); }",
        "public int findRate(int id) { return Optional.of(id).map(RateClient::half).orElse(0); }\n\
         private static int half(int id) { return id / 2; }",
    ];
    for (at, body) in bodies.iter().enumerate() {
        let found = covered(&format!("memory{at}"), &client("public class RateClient", body));
        assert_eq!(found.len(), 1, "{body}: {found:?}");
        assert_eq!(found[0]["verdict"], "unsettled", "{body}");
        assert_eq!(found[0]["line"], 8);
        assert_eq!(found[0]["bodies"], json!(["lib/RateClient#findRate(I)I"]), "{body}");
    }
}

#[test]
fn every_method_the_body_calls_is_asked_about() {
    let body = "public int findRate(int id) { return scaled(id) + half(id); }\n\
        protected int scaled(int id) { return id * 2; }\nprivate int half(int id) { return id / 2; }";
    let found = covered("chain", &client("public class RateClient", body));
    assert_eq!(
        found[0]["bodies"],
        json!(["lib/RateClient#findRate(I)I", "lib/RateClient#scaled(I)I"])
    );
}

#[test]
fn a_body_nothing_can_override_needs_no_answer() {
    let body = "public int findRate(int id) { return id * 2; }";
    let found = covered("final", &client("public final class RateClient", body));
    assert_eq!(
        (&found[0]["verdict"], &found[0]["bodies"]),
        (&json!("exempt"), &Value::Null)
    );
}

#[test]
fn a_body_that_may_do_io_stays_unknown() {
    let bodies = [
        "public int findRate(int id) { throw new UnsupportedOperationException(); }",
        "private final Map<Integer, Integer> known;\n\
         public RateClient(Map<Integer, Integer> known) { this.known = known; }\n\
         public int findRate(int id) { return known.get(id); }",
        "private final Map<Integer, Integer> known;\n\
         public RateClient(Map<Integer, Integer> known) { this.known = Collections.unmodifiableMap(known); }\n\
         public int findRate(int id) { return known.get(id); }",
        "private Map<Integer, Integer> known = new HashMap<>();\n\
         public void use(Map<Integer, Integer> other) { known = other; }\n\
         public int findRate(int id) { return known.get(id); }",
        "Map<Integer, Integer> known = new HashMap<>();\n\
         public int findRate(int id) { return known.get(id); }",
        "private final IntUnaryOperator remote;\n\
         public RateClient(IntUnaryOperator remote) { this.remote = remote; }\n\
         public int findRate(int id) { return remote.applyAsInt(id); }",
        "private final Map<Integer, Integer> known = new HashMap<>();\n\
         private final Function<Integer, Integer> remote;\n\
         public RateClient(Function<Integer, Integer> remote) { this.remote = remote; }\n\
         public int findRate(int id) { return known.computeIfAbsent(id, remote); }",
        "private final Map<Integer, Integer> known;\n\
         public RateClient(Comparator<Integer> order) { known = new TreeMap<>(order); }\n\
         public int findRate(int id) { return known.get(id); }",
        "private final Map<Integer, Integer> known;\n\
         public RateClient(Map<Integer, Integer> all) { if (all == null) { all = new HashMap<>(); } known = all; }\n\
         public int findRate(int id) { return known.get(id); }",
        "private final AbstractMap<Integer, Integer> known;\n\
         public RateClient(AbstractMap<Integer, Integer> known) { this.known = known; }\n\
         public int findRate(int id) { return known.get(id); }",
        "private final Map<Integer, Integer> known = new HashMap<>();\n\
         private final Function<Integer, Integer> load = key -> key;\n\
         public int findRate(int id) { return known.computeIfAbsent(id, load); }",
        "private final List<Supplier<Integer>> all = new ArrayList<>();\n\
         public int findRate(int id) { return all.stream().map(Supplier::get).findFirst().orElse(0); }",
        "private Map<Integer, Integer> known = new HashMap<>();\n\
         class Setter { void use(Map<Integer, Integer> other) { known = other; } }\n\
         public int findRate(int id) { return known.get(id); }",
        "interface Remote { int fetch(int id); }\nprivate final Remote remote;\n\
         public RateClient(Remote remote) { this.remote = remote; }\n\
         public int findRate(int id) {\n\
         return Optional.of(id).map(a -> Optional.of(a).map(remote::fetch).orElse(0)).orElse(0); }",
        "interface Remote { int fetch(int id); }\nprivate final Remote remote;\n\
         public RateClient(Remote remote) { this.remote = remote; }\n\
         public int findRate(int id) {\n\
         return Optional.of(id).map(a -> Optional.of(a).map(b -> remote.fetch(b)).orElse(0)).orElse(0); }",
        "@Retention(java.lang.annotation.RetentionPolicy.RUNTIME) @interface Advised {}\n\
         @Advised public int findRate(int id) { return id; }",
    ];
    for (at, body) in bodies.iter().enumerate() {
        let lib = client("public class RateClient", body).replace("@Retention", "@java.lang.annotation.Retention");
        let found = covered(&format!("io{at}"), &lib);
        assert_eq!(found, Vec::<Value>::new(), "{body}");
    }
}

#[test]
fn an_annotation_on_any_supertype_keeps_the_call_unknown() {
    let advised = "@java.lang.annotation.Retention(java.lang.annotation.RetentionPolicy.RUNTIME) @interface Advised {}";
    let body = "public int findRate(int id) { return id; }";
    let cases = [
        ("@Advised class Base {}", "extends Base", 0),
        ("@Advised class Top {} class Base extends Top {}", "extends Base", 0),
        ("@Advised interface Rates {}", "implements Rates", 0),
        (
            "interface Rates { @Advised int findRate(int id); }",
            "implements Rates",
            0,
        ),
        (
            "interface Rates { @Advised int other(); int findRate(int id); }",
            "implements Rates",
            1,
        ),
    ];
    for (at, (above, clause, rows)) in cases.into_iter().enumerate() {
        let other = if rows == 1 {
            "public int other() { return 1; }"
        } else {
            ""
        };
        let rates = client(&format!("public class RateClient {clause}"), &format!("{body}{other}"));
        let lib = format!("{rates}\n{above}\n{advised}\n");
        assert_eq!(covered(&format!("advised{at}"), &lib).len(), rows, "{above}");
    }
}

fn open(name: &str, role: &str, files: &[(&str, &str)]) -> Value {
    let root = scratch(&format!("overriders-{name}"));
    let base = client(
        "public class RateClient",
        "public int findRate(int id) { return id; }\npublic int other() { return 1; }",
    );
    let shape = "package lib; public interface Shape { default int side() { return 1; } int area(); }";
    compile(
        &root,
        "lib",
        &[("lib/RateClient.java", &base), ("lib/Shape.java", shape)],
        &[],
    );
    compile(&root, "remote", files, &["lib"]);
    let requests = [
        json!({ "id": "lib", "sets": [set(&root, "main", "lib")] }),
        json!({ "id": "remote", "needs": ["lib"], "sets": [set(&root, role, "remote")] }),
    ];
    let plan = json!([{ "id": "lib" }, { "id": "remote", "needs": ["lib"] }]);
    let built = build(&root, "inbox", &requests, &plan);
    let _ = std::fs::remove_dir_all(root);
    built.report["openBodies"].clone()
}

const REMOTE: (&str, &str) = (
    "remote/Http.java",
    "package remote; public class Http extends lib.RateClient { public int findRate(int id) { return -id; } }",
);

#[test]
fn the_index_lists_the_bodies_another_module_overrides() {
    assert_eq!(open("main", "main", &[REMOTE]), json!(["lib/RateClient#findRate(I)I"]));
    assert_eq!(open("test", "test", &[REMOTE]), json!([]));
    let square = "package remote; public class Square implements lib.Shape { public int side() { return 2; } \
        public int area() { return 4; } }";
    assert_eq!(open("interface", "main", &[("remote/Square.java", square)]), json!([]));
}

#[test]
fn a_class_declared_twice_opens_itself_and_what_it_extends() {
    let root = scratch("overriders-twice");
    let base = client("public class RateClient", "public int findRate(int id) { return id; }");
    compile(&root, "lib", &[("lib/RateClient.java", &base)], &[]);
    compile(&root, "one", &[REMOTE], &["lib"]);
    compile(&root, "two", &[REMOTE], &["lib"]);
    let module = |id: &str, needs: Value| json!({ "id": id, "needs": needs, "sets": [set(&root, "main", id)] });
    let requests = [
        module("lib", json!([])),
        module("one", json!(["lib"])),
        module("two", json!(["lib"])),
    ];
    let plan = json!([{ "id": "lib" }, { "id": "one", "needs": ["lib"] }, { "id": "two", "needs": ["lib"] }]);
    let built = build(&root, "inbox", &requests, &plan);
    assert_eq!(built.report["openBodies"], json!(["lib/RateClient", "remote/Http"]));
    let _ = std::fs::remove_dir_all(root);
}
