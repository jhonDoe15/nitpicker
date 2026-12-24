use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const LIB: &[(&str, &str)] = &[
    ("lib/Greeter.java", "package lib; public interface Greeter { String greet(String name); }"),
    (
        "lib/Base.java",
        "package lib; public class Base { public static final int LIMIT = 3; public String field; public void start() {} \
         public void unused() {} void quiet() {} }",
    ),
    ("lib/Reflected.java", "package lib; public class Reflected { private String secret; }"),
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

fn scratch(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("nitpicker-engine-index-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("scratch");
    folder
}

fn compile(root: &Path, set: &str, files: &[(&str, &str)], class_path: &[&str]) {
    let source = root.join(set).join("src");
    let paths: Vec<PathBuf> = files
        .iter()
        .map(|(name, text)| {
            let path = source.join(name);
            std::fs::create_dir_all(path.parent().expect("parent")).expect("folders");
            std::fs::write(&path, text).expect("source");
            path
        })
        .collect();
    let javac = Path::new(&std::env::var("JAVA_HOME").expect("JAVA_HOME")).join("bin").join("javac");
    let entries = std::env::join_paths(class_path.iter().map(|other| root.join(other).join("classes"))).expect("class path");
    let mut command = Command::new(javac);
    command.arg("-d").arg(root.join(set).join("classes")).arg("-cp").arg(entries).args(paths);
    assert!(command.env_remove("JAVA_TOOL_OPTIONS").status().expect("javac runs").success());
}

fn set(root: &Path, role: &str, name: &str) -> Value {
    json!({ "role": role, "classes": [root.join(name).join("classes")], "sources": [root.join(name).join("src")] })
}

fn requests(root: &Path) -> Vec<Value> {
    vec![
        json!({ "id": "lib", "published": false, "sets": [set(root, "main", "lib"), set(root, "test", "libTest")] }),
        json!({ "id": "app", "needs": ["lib"], "published": true, "sets": [set(root, "main", "app")] }),
    ]
}

struct Built {
    report: Value,
    answers: String,
}

impl Built {
    fn answer(&self, symbol: &str) -> Value {
        let lines = self.answers.lines().map(|line| serde_json::from_str::<Value>(line).expect("json"));
        lines.into_iter().find(|line| line["symbol"] == symbol).unwrap_or_else(|| panic!("no {symbol} in {}", self.answers))
    }
}

fn build(root: &Path, name: &str, requests: &[Value]) -> Built {
    let (inbox, report, answers) = (root.join(name), root.join(format!("{name}.json")), root.join(format!("{name}.jsonl")));
    let mut session = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    session.arg("--debug").arg(format!("build-index={}", answers.display())).arg("session").arg("--inbox").arg(&inbox);
    let session = session.stderr(Stdio::piped()).spawn().expect("session starts");
    let waited = Instant::now();
    while !inbox.join("session.json").exists() {
        assert!(waited.elapsed() < Duration::from_secs(30), "the session did not announce itself");
        std::thread::sleep(Duration::from_millis(10));
    }
    for (at, request) in requests.iter().enumerate() {
        let part = inbox.join(format!("{at}.part"));
        std::fs::write(&part, request.to_string()).expect("request");
        std::fs::rename(part, inbox.join(format!("{at}.index-module.json"))).expect("rename");
    }
    let plan = json!({ "report": report, "modules": [{ "id": "lib" }, { "id": "app", "needs": ["lib"] }] });
    std::fs::write(inbox.join("plan.part"), plan.to_string()).expect("plan");
    std::fs::rename(inbox.join("plan.part"), inbox.join("finish")).expect("finish");
    let output = session.wait_with_output().expect("session ends");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let report = serde_json::from_str(&std::fs::read_to_string(&report).expect("report")).expect("json");
    Built { report, answers: std::fs::read_to_string(answers).expect("answers") }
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
    assert_eq!(field["users"], json!(["Read Main app/Main#run", "Write Test lib/BaseTest#set"]));
    assert_eq!(built.answer("lib/Base#unused()V")["users"], json!(["Call Main app/Main#inherited"]));
    let start = built.answer("lib/Base#start()V");
    assert_eq!((&start["overriders"], &start["users"]), (&json!(["app/Main#start()V"]), &json!([])));
    assert_eq!(built.answer("app/Main#start()V")["overrides"], json!(["lib/Base#start()V"]));
    assert_eq!(built.answer("app/Main#start()V")["users"], json!(["Call Main app/Main#run"]));
    assert_eq!(built.answer("lib/Base#LIMIT:I")["users"]["unknown"], "a compile-time constant is copied into its readers");
    assert_eq!(built.answer("lib/Base")["subtypes"], json!(["app/Main"]));
    let greeter = built.answer("lib/Greeter");
    assert!(greeter["users"].as_array().expect("users").contains(&json!("Lambda Main app/Main#run")), "{greeter}");
    let secret = built.answer("lib/Reflected#secret:Ljava/lang/String;");
    assert_eq!((&secret["users"], &secret["named"]), (&json!([]), &json!(true)));
    assert_eq!(built.answer("lib/Base#unused()V")["published"], json!(false));
    assert_eq!(built.answer("app/Main")["published"], json!(true));
    let modules = built.report["modules"].as_array().expect("modules");
    assert!(modules.iter().all(|module| module["unknown"].is_null() && module["bytes"]["references"].as_u64() > Some(0)));
    let reversed: Vec<Value> = requests(&root).into_iter().rev().collect();
    assert_eq!(build(&root, "reversed", &reversed).answers, built.answers);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_missing_or_partial_module_makes_what_it_can_see_unknown() {
    let root = fixture("missing");
    let only_lib = build(&root, "without-app", &requests(&root)[..1]);
    assert_eq!(only_lib.answer("lib/Base#unused()V")["users"]["unknown"], "module app is not in the index");
    let only_app = build(&root, "without-lib", &requests(&root)[1..]);
    assert_eq!(only_app.answer("app/Main#run()I")["users"], json!([]));
    std::fs::write(root.join("app/src/app/Broken.java"), "package app; class Broken {}").expect("source");
    let partial = build(&root, "partial", &requests(&root));
    assert_eq!(partial.answer("lib/Base#unused()V")["users"]["unknown"], "module app is not whole");
    assert_eq!(partial.answer("app/Main#run()I")["users"]["unknown"], "module app is not whole");
    let _ = std::fs::remove_dir_all(root);
}
