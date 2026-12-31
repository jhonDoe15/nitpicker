//! The outputs of the fact commands hold to `spec/engine-facts.schema.json`, each against the definition of its
//! command: each run here is checked with the repository's own JSON Schema validator (Ajv, run by Node).
use std::path::{Path, PathBuf};
use std::process::Command;

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

fn engine(args: &[&str]) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(args)
        .current_dir(ROOT)
        .output()
        .expect("engine runs");
    assert!(
        output.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("utf-8")
}

fn scratch() -> PathBuf {
    let folder = std::env::temp_dir().join(format!("nitpicker-engine-fact-schemas-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("scratch");
    folder
}

fn path(path: &Path) -> &str {
    path.to_str().expect("path")
}

/// A file list of one Java source with a method, a field and a lambda field.
fn java_list(folder: &Path) -> PathBuf {
    let source = folder.join("Sample.java");
    std::fs::write(
        &source,
        "package p;\nclass Sample {\n    int f;\n    Runnable r = () -> { };\n    int get() { return f; }\n}\n",
    )
    .expect("java");
    let list = folder.join("java-list.txt");
    std::fs::write(&list, format!("{}\tSample.java", source.display())).expect("list");
    list
}

/// A request of `java-review` for one file with an overflowing sum.
fn java_review_request(folder: &Path) -> PathBuf {
    let source = folder.join("Sum.java");
    std::fs::write(
        &source,
        "class Sum { int f(int from) { return Math.min(from + Integer.MAX_VALUE, 3); } }\n",
    )
    .expect("java");
    let file = serde_json::json!({ "path": path(&source), "display": "Sum.java", "part": "main" });
    let request = folder.join("review.jsonl");
    std::fs::write(&request, format!("{{\"checks\":[\"MaxValueOverflow\"]}}\n{file}\n")).expect("request");
    request
}

/// A request of `java-suppressions` for one silenced class.
fn java_suppressions_request(folder: &Path) -> PathBuf {
    let source = folder.join("Silenced.java");
    std::fs::write(&source, "@SuppressWarnings(\"PMD\")\nclass Silenced {}\n").expect("java");
    let file = serde_json::json!({ "path": path(&source), "display": "Silenced.java" });
    let request = folder.join("suppressions.jsonl");
    std::fs::write(&request, format!("{{\"suppressible\":[],\"accepted\":[]}}\n{file}\n")).expect("request");
    request
}

/// A file list of the custom-rule TypeScript sources and one file no parser reads.
fn typescript_list(folder: &Path) -> PathBuf {
    let sources = Path::new(ROOT).join("tests/fixtures/custom-rules/typescript/src");
    let mut lines: Vec<String> = std::fs::read_dir(&sources)
        .expect("sources")
        .map(|entry| entry.expect("entry").path())
        .filter(|file| file.is_file())
        .map(|file| {
            format!(
                "{}\t{}",
                file.display(),
                file.file_name().expect("name").to_string_lossy()
            )
        })
        .collect();
    let broken = folder.join("broken.ts");
    std::fs::write(&broken, "let = ;\nimport a from './a';\n").expect("typescript");
    lines.push(format!("{}\tbroken.ts", broken.display()));
    let list = folder.join("list.txt");
    std::fs::write(&list, lines.join("\n")).expect("list");
    list
}

fn read(file: &Path) -> String {
    std::fs::read_to_string(file).expect("output")
}

/// Each output: the definition it holds to, whether it is JSON lines, and the text.
fn outputs(folder: &Path) -> Vec<(&'static str, bool, String)> {
    let list = typescript_list(folder);
    let list = path(&list);
    let mut found = vec![
        (
            "typescript-structure",
            false,
            engine(&["typescript-structure", "--files", list]),
        ),
        ("typescript-reuse", true, engine(&["typescript-reuse", "--files", list])),
        (
            "java-reuse",
            true,
            engine(&["java-reuse", "--files", path(&java_list(folder))]),
        ),
        (
            "java-review",
            true,
            engine(&["java-review", "--in", path(&java_review_request(folder))]),
        ),
        (
            "java-suppressions",
            true,
            engine(&["java-suppressions", "--in", path(&java_suppressions_request(folder))]),
        ),
        (
            "typescript-imports",
            true,
            engine(&["typescript-imports", "--files", list]),
        ),
    ];
    let (structure, classes) = (folder.join("structure.json"), folder.join("classes.json"));
    engine(&[
        "java-structure",
        "--structure",
        path(&structure),
        "--classes",
        path(&classes),
        "--project",
        "tests/fixtures/java-structure",
        ".",
    ]);
    found.push(("java-structure", false, read(&structure)));
    found.push(("java-structure-classes", false, read(&classes)));
    let design = folder.join("design.json");
    let design_files = folder.join("design-files.txt");
    std::fs::write(&design_files, "src/main/java/sale/Basket.java\nsrc/main/java/sale/Label.java\nsrc/main/java/sale/Receipt.java\nsrc/main/java/sale/Till.java\n").expect("list");
    engine(&[
        "java-design-facts",
        "--out",
        path(&design),
        "--project",
        "../languages/java/adapters/design/fixtures/lombok",
        "--files",
        path(&design_files),
    ]);
    found.push(("java-design-facts", false, read(&design)));
    let context = folder.join("context.json");
    let context_files = folder.join("context-files.txt");
    let shop = "src/main/java/shop";
    let listed = [
        "api/Shop.java",
        "broken/Broken.java",
        "model/Customer.java",
        "service/OrderServiceImpl.java",
    ];
    let listed: Vec<String> = listed.iter().map(|file| format!("{shop}/{file}")).collect();
    std::fs::write(&context_files, listed.join("\n")).expect("list");
    let project = "tests/fixtures/code-model";
    engine(&[
        "context",
        "--language",
        "java",
        "--out",
        path(&context),
        "--project",
        project,
        "--files",
        path(&context_files),
    ]);
    found.push(("context", false, read(&context)));
    let calls = folder.join("call-sites.json");
    let calls_files = folder.join("call-sites-files.txt");
    std::fs::write(&calls_files, "call-sites/oracle.mts\n").expect("list");
    engine(&[
        "call-sites",
        "--out",
        path(&calls),
        "--project",
        "../evals/rule-proof",
        "--files",
        path(&calls_files),
    ]);
    found.push(("call-sites", false, read(&calls)));
    for (language, project, source) in [
        (
            "java",
            "tests/fixtures/code-model",
            "src/main/java/shop/service/OrderServiceImpl.java",
        ),
        ("typescript", "../evals/rule-proof", "call-sites/oracle.mts"),
        ("rust", "tests/fixtures/rust/rules", "sample.rs"),
    ] {
        let state = folder.join(format!("state-{language}.json"));
        let state_files = folder.join(format!("state-{language}-files.txt"));
        std::fs::write(&state_files, format!("{source}\n")).expect("list");
        engine(&[
            "state",
            "--language",
            language,
            "--out",
            path(&state),
            "--project",
            project,
            "--files",
            path(&state_files),
        ]);
        found.push(("state", false, read(&state)));
    }
    let java_calls = folder.join("call-sites-java.json");
    let java_calls_files = folder.join("call-sites-java-files.txt");
    std::fs::write(&java_calls_files, "Sample.java\n").expect("list");
    let sample = "class Sample { private int f(int a) { return a; } int g() { return f(1); } }";
    std::fs::write(folder.join("Sample.java"), sample).expect("source");
    let out = [
        "--out",
        path(&java_calls),
        "--project",
        path(folder),
        "--files",
        path(&java_calls_files),
    ];
    engine(&[&["call-sites", "--language", "java"][..], &out].concat());
    found.push(("call-sites", false, read(&java_calls)));
    let rust_calls = folder.join("call-sites-rust.json");
    let rust_calls_files = folder.join("call-sites-rust-files.txt");
    std::fs::write(&rust_calls_files, "sample.rs\n").expect("list");
    std::fs::write(folder.join("sample.rs"), "fn f(a: u8) -> u8 { a }\nfn g() { f(1); }\n").expect("source");
    let out = [
        "--out",
        path(&rust_calls),
        "--project",
        path(folder),
        "--files",
        path(&rust_calls_files),
    ];
    engine(&[&["call-sites", "--language", "rust"][..], &out].concat());
    found.push(("call-sites", false, read(&rust_calls)));
    for language in ["typescript", "java", "rust"] {
        let project = format!("tests/fixtures/helper-index/{language}");
        let (listed, out) = (
            folder.join(format!("helpers-{language}.txt")),
            folder.join(format!("helpers-{language}.json")),
        );
        let files = match language {
            "typescript" => "app/src/a.ts\napp/src/back.ts\n",
            "java" => "src/main/java/money/Money.java\nsrc/main/java/billing/Invoice.java\n",
            _ => "src/lib.rs\nsrc/text/mod.rs\nsrc/user.rs\n",
        };
        std::fs::write(&listed, files).expect("list");
        engine(&[
            "helpers",
            "--language",
            language,
            "--out",
            path(&out),
            "--project",
            &project,
            "--files",
            path(&listed),
        ]);
        found.push(("helpers", false, read(&out)));
    }
    let rust_context = folder.join("rust-context.json");
    let rust_context_files = folder.join("rust-context-files.txt");
    std::fs::write(&rust_context_files, "sample.rs\n").expect("list");
    let rust_project = "tests/fixtures/rust/rules";
    engine(&[
        "context",
        "--language",
        "rust",
        "--out",
        path(&rust_context),
        "--project",
        rust_project,
        "--files",
        path(&rust_context_files),
    ]);
    found.push(("context", false, read(&rust_context)));
    let effects_classes = Path::new(ROOT).join("tests/fixtures/effects/classes");
    let input = folder.join("effects-input.txt");
    let unreadable = folder.join("unreadable");
    std::fs::create_dir_all(&unreadable).expect("folder");
    std::fs::write(unreadable.join("Broken.class"), "not a class file").expect("class");
    let module = |name: &str| effects_classes.join(name).display().to_string();
    let request = format!(
        "main {}\nmain {}\nclasspath {}\n",
        module("module"),
        unreadable.display(),
        module("stubs")
    );
    std::fs::write(&input, request).expect("input");
    let effects = folder.join("effects.json");
    engine(&["effects", "--input", path(&input), "--output", path(&effects)]);
    found.push(("effects", false, read(&effects)));
    let spring = Path::new(ROOT).join("tests/fixtures/spring-arch-classes");
    let spring_arch = folder.join("spring-arch.json");
    let folders = ["main", "unit", "other"].map(|name| spring.join(name).display().to_string());
    engine(&[
        "spring-arch",
        path(&spring_arch),
        &folders[0],
        &folders[1],
        &folders[2],
        "--classpath",
        path(&spring.join("stubs")),
    ]);
    found.push(("spring-arch", false, read(&spring_arch)));
    let (module_request, module_hand_back) = (folder.join("module.json"), folder.join("module-hand-back.json"));
    let families =
        serde_json::json!([{ "name": "wrong", "command": "java-structure", "arguments": ["--no-such-flag"] }]);
    std::fs::write(
        &module_request,
        serde_json::json!({ "handBack": path(&module_hand_back), "families": families }).to_string(),
    )
    .expect("request");
    engine(&["java-module", path(&module_request)]);
    found.push(("java-module", false, read(&module_hand_back)));
    let (inbox, index) = (folder.join("inbox"), folder.join("index.json"));
    std::fs::create_dir_all(&inbox).expect("inbox");
    let plan = serde_json::json!({ "modules": [{ "id": "absent" }], "report": path(&index) });
    std::fs::write(inbox.join("finish"), plan.to_string()).expect("plan");
    engine(&["session", "--inbox", path(&inbox)]);
    found.push(("build-index", false, read(&index)));
    if let Some(compiler) = compiler() {
        let project = "tests/fixtures/typescript-typed/contracts/tsconfig.json";
        found.push((
            "typescript-typed",
            false,
            engine(&[
                "typescript-typed",
                "--compiler",
                path(&compiler),
                "--project",
                project,
                "--checks",
                "public-contracts",
            ]),
        ));
    }
    found
}

/// The TypeScript 7 compiler the repository installs, when it is there for this platform.
fn compiler() -> Option<PathBuf> {
    let platform = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => "linux-x64",
        ("linux", "aarch64") => "linux-arm64",
        ("macos", "x86_64") => "darwin-x64",
        ("macos", "aarch64") => "darwin-arm64",
        ("windows", "x86_64") => "win32-x64",
        ("windows", "aarch64") => "win32-arm64",
        _ => return None,
    };
    let name = if cfg!(windows) { "tsc.exe" } else { "tsc" };
    let installed = Path::new(ROOT).join(format!("../node_modules/@typescript/typescript-{platform}/lib/{name}"));
    installed.is_file().then_some(installed)
}

const VALIDATE: &str = r"
const Ajv = require('ajv');
const fs = require('node:fs');
const [schemaFile, definition, lines, file] = process.argv.slice(1);
const ajv = new Ajv({ allErrors: true });
const schema = JSON.parse(fs.readFileSync(schemaFile, 'utf8'));
ajv.addSchema(schema);
const validate = ajv.getSchema(`${schema.$id}#/definitions/${definition}`);
const text = fs.readFileSync(file, 'utf8');
const values = lines === 'lines' ? text.split('\n').filter((line) => line !== '').map((line) => JSON.parse(line)) : [JSON.parse(text)];
const failed = values.filter((value) => !validate(value));
for (const value of failed.slice(0, 3)) {
  console.log(definition, JSON.stringify(value).slice(0, 200), JSON.stringify(validate.errors.slice(0, 5)));
}
process.exit(failed.length === 0 ? 0 : 1);
";

#[test]
fn each_fact_output_holds_to_its_schema() {
    let folder = scratch();
    let schema = Path::new(ROOT).join("../spec/engine-facts.schema.json");
    let mut failures = Vec::new();
    for (definition, lines, text) in outputs(&folder) {
        let file = folder.join(format!("{definition}.out"));
        std::fs::write(&file, &text).expect("output");
        let run = Command::new("node")
            .arg("-e")
            .arg(VALIDATE)
            .arg(&schema)
            .arg(definition)
            .arg(if lines { "lines" } else { "document" })
            .arg(&file)
            .current_dir(Path::new(ROOT).join(".."))
            .output()
            .expect("node runs");
        if !run.status.success() {
            failures.push(format!(
                "{}{}",
                String::from_utf8_lossy(&run.stdout),
                String::from_utf8_lossy(&run.stderr)
            ));
        }
    }
    let _ = std::fs::remove_dir_all(&folder);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn every_fact_command_hands_files_back_in_one_form() {
    let folder = scratch().join("hand-backs");
    std::fs::create_dir_all(&folder).expect("folder");
    let outputs = outputs(&folder);
    let _ = std::fs::remove_dir_all(&folder);
    let text = |name: &str| {
        outputs
            .iter()
            .find(|(definition, _, _)| *definition == name)
            .map(|(_, _, text)| text.clone())
            .expect("output")
    };
    let document = |name: &str| -> serde_json::Value { serde_json::from_str(&text(name)).expect("json") };
    let broken = serde_json::json!({ "file": "broken.ts", "reason": "unparsed" });
    let without_detail = |mut hand_back: serde_json::Value| {
        assert!(hand_back["detail"].is_string(), "{hand_back}");
        hand_back.as_object_mut().expect("object").remove("detail");
        hand_back
    };
    let structure = document("typescript-structure");
    assert_eq!(
        structure["handBacks"]
            .as_array()
            .expect("handBacks")
            .iter()
            .cloned()
            .map(without_detail)
            .collect::<Vec<_>>(),
        [broken.clone()]
    );
    let lines: Vec<serde_json::Value> = text("typescript-reuse")
        .lines()
        .map(|line| serde_json::from_str(line).expect("json"))
        .collect();
    assert_eq!(lines[0]["command"], "typescript-reuse");
    let hand_backs: Vec<serde_json::Value> = lines
        .iter()
        .filter(|line| !line["handBack"].is_null())
        .map(|line| without_detail(line["handBack"].clone()))
        .collect();
    assert!(hand_backs.contains(&broken), "{hand_backs:?}");
    let effects = document("effects");
    let unread = effects["handBacks"].as_array().expect("handBacks");
    assert!(
        unread.len() == 1
            && unread[0]["file"]
                .as_str()
                .is_some_and(|file| file.ends_with("Broken.class")),
        "{unread:?}"
    );
    assert_eq!(effects["skipped"], 1);
}
