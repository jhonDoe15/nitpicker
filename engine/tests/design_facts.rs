//! Runs `java-design-facts` on each design fixture of the Java adapter (`languages/java/adapters/design/fixtures`) and
//! compares `modules`, `types` and `callables` with `fixtures/design-facts/<fixture>.json`, first written by the javac-based
//! program that the engine replaced. The JSON is
//! compared as parsed values, so key order and spacing do not matter. The file list is what the adapter's
//! `designSourceFiles` makes: the `.java` files under each source root but `module-info.java` and `package-info.java`,
//! relative to the fixture and sorted by text.
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const FIXTURES: &str = "../languages/java/adapters/design/fixtures";
const SOURCE_ROOT: &str = "src/main/java";
const SKIPPED: [&str; 2] = ["module-info.java", "package-info.java"];

const CASES: &[&str] = &[
    "adorned",
    "bound-returns",
    "call-targets",
    "collaborators",
    "constants",
    "contract",
    "corners",
    "decisions",
    "entries",
    "escape",
    "forwarding",
    "hierarchy",
    "launchers",
    "lifecycle",
    "lombok",
    "member-types",
    "method-references",
    "modules",
    "mutators",
    "pass-through",
    "questions",
    "references",
    "refusals",
    "resolution",
    "stored-state",
    "syntax",
    "written-types",
];

fn engine(project: &Path, list: &Path, out: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["java-design-facts", "--out"])
        .arg(out)
        .arg("--project")
        .arg(project)
        .arg("--files")
        .arg(list)
        .output()
        .expect("engine runs")
}

fn scratch(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("nitpicker-engine-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("folder");
    folder
}

fn json(path: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(path).expect("file")).expect("json")
}

/// The `.java` files under `folder`, named by `prefix` and what is below it.
fn collect(folder: &Path, prefix: &str, found: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    for entry in entries {
        let path = entry.expect("entry").path();
        let name = format!("{prefix}/{}", path.file_name().expect("name").to_string_lossy());
        if path.is_dir() {
            collect(&path, &name, found);
        } else if name.ends_with(".java") && !SKIPPED.iter().any(|skipped| name.ends_with(&format!("/{skipped}"))) {
            found.push(name);
        }
    }
}

/// Forms where the grammar's tree and javac's differ; the sources are under `fixtures/design-facts-edge`.
#[test]
fn rare_forms_read_as_javac_reads_them() {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let out = scratch("design-facts-edge");
    let list = out.join("files.txt");
    std::fs::write(&list, "src/main/java/edge/Edge.java\nsrc/main/java/edge/Holder.java\n").expect("list");
    let facts = out.join("facts.json");
    let run = engine(&tests.join("fixtures/design-facts-edge"), &list, &facts);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let (got, expected) = (json(&facts), json(&tests.join("fixtures/design-facts/edge.json")));
    for key in ["modules", "types", "callables"] {
        assert_eq!(got[key], expected[key], "{key}");
    }
    let _ = std::fs::remove_dir_all(out);
}

/// Known upstream bugs of the javac program, which looked for `...` in the source text with a regular expression: it
/// missed a parameter named in other than ASCII letters, and the parameters of a record with a compact constructor.
#[test]
fn varargs_are_found_however_they_are_written() {
    let project = scratch("design-facts-varargs");
    std::fs::create_dir_all(project.join("src")).expect("folder");
    let source = "record Rec(int a, String... rest) {\n  Rec {}\n  void f(String... \u{e9}) {}\n}\n";
    std::fs::write(project.join("src/Rec.java"), source).expect("source");
    let list = project.join("files.txt");
    std::fs::write(&list, "src/Rec.java\n").expect("list");
    let facts = project.join("facts.json");
    assert!(engine(&project, &list, &facts).status.success());
    let variadic: Vec<bool> = json(&facts)["callables"]
        .as_array()
        .expect("callables")
        .iter()
        .filter_map(|callable| callable["params"].as_array()?.last())
        .map(|parameter| parameter["variadic"] == Value::from(true))
        .collect();
    assert!(
        !variadic.is_empty() && variadic.iter().all(|found| *found),
        "{variadic:?}"
    );
    let _ = std::fs::remove_dir_all(project);
}

#[test]
fn the_facts_match_the_javac_program_on_every_design_fixture() {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join(FIXTURES);
    let out = scratch("design-facts");
    let mut failures = Vec::new();
    for name in CASES {
        let project = fixtures.join(name);
        let roots: &[&str] = if *name == "modules" {
            &["app/src/main/java", "core/src/main/java"]
        } else {
            &[SOURCE_ROOT]
        };
        let mut files = Vec::new();
        for root in roots {
            collect(&project.join(root), root, &mut files);
        }
        files.sort();
        let list = out.join(format!("{name}.txt"));
        std::fs::write(&list, files.join("\n")).expect("list");
        let facts = out.join(format!("{name}.json"));
        let run = engine(&project, &list, &facts);
        if !run.status.success() {
            failures.push(format!("{name}: {}", String::from_utf8_lossy(&run.stderr)));
            continue;
        }
        let (got, expected) = (
            json(&facts),
            json(&tests.join(format!("fixtures/design-facts/{name}.json"))),
        );
        let header = (&got["schemaVersion"], &got["command"], &got["handBacks"]);
        if header
            != (
                &Value::from(1),
                &Value::from("java-design-facts"),
                &Value::Array(Vec::new()),
            )
        {
            failures.push(format!("{name}: header {header:?}"));
        }
        for key in ["modules", "types", "callables"] {
            if got[key] != expected[key] {
                failures.push(format!(
                    "{name} {key}:\n got      {}\n expected {}",
                    got[key], expected[key]
                ));
            }
        }
    }
    let _ = std::fs::remove_dir_all(out);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A file the grammar rejects is handed back with its line, and the facts are of the others.
#[test]
fn a_file_with_a_syntax_error_is_handed_back_and_the_rest_are_read() {
    let project = scratch("design-facts-broken");
    std::fs::create_dir_all(project.join("src")).expect("folder");
    std::fs::write(project.join("src/Broken.java"), "class Broken {\n  void run( {\n}\n").expect("source");
    std::fs::write(project.join("src/Fine.java"), "class Fine {}\n").expect("source");
    let list = project.join("files.txt");
    std::fs::write(&list, "src/Broken.java\nsrc/Fine.java\n").expect("list");
    let facts = project.join("facts.json");
    assert!(engine(&project, &list, &facts).status.success());
    let got = json(&facts);
    assert_eq!(got["handBacks"][0]["file"], "src/Broken.java");
    assert!(
        got["handBacks"][0]["detail"]
            .as_str()
            .expect("detail")
            .starts_with("syntax error at line ")
    );
    assert_eq!(got["types"][0]["name"], "Fine");
    assert_eq!(got["types"].as_array().map(Vec::len), Some(1));
    let _ = std::fs::remove_dir_all(project);
}

/// The two forms of Java 25 the grammar lacks: statements before `super(..)` or `this(..)`, and a module import.
#[test]
fn java_25_constructor_bodies_and_module_imports_are_read() {
    let project = scratch("design-facts-java25");
    std::fs::create_dir_all(project.join("src")).expect("folder");
    let source = "import /* all of it */ module java.base;\nclass A {\n  A(int a) {\n    check(a);\n    super();\n  }\n  A() {\n    int b = 1; /* c */\n    this(b);\n  }\n  static void check(int a) {}\n}\nclass B extends Outer.Inner {\n  B(Outer o) {\n    A.check(1);\n    o.super();\n  }\n}\n";
    std::fs::write(project.join("src/A.java"), source).expect("source");
    let list = project.join("files.txt");
    std::fs::write(&list, "src/A.java\n").expect("list");
    let facts = project.join("facts.json");
    assert!(engine(&project, &list, &facts).status.success());
    let got = json(&facts);
    assert_eq!(got["handBacks"], Value::Array(Vec::new()));
    let constructors: Vec<&Value> = got["callables"]
        .as_array()
        .expect("callables")
        .iter()
        .filter(|callable| callable["kind"] == "constructor")
        .collect();
    assert_eq!(constructors.len(), 3, "{got}");
    assert!(
        constructors[1]["calls"][0]["target"]
            .as_str()
            .expect("target")
            .contains("<init>"),
        "{got}"
    );
    let _ = std::fs::remove_dir_all(project);
}

/// A `lombok.config` that is not UTF-8 is read, not taken for one that renames the getters.
#[test]
fn a_latin_1_lombok_config_is_read() {
    let project = scratch("design-facts-lombok");
    std::fs::create_dir_all(project.join("src")).expect("folder");
    let source = "import lombok.Getter;\n@Getter class Box {\n  private int size;\n}\n";
    std::fs::write(project.join("src/Box.java"), source).expect("source");
    let list = project.join("files.txt");
    std::fs::write(&list, "src/Box.java\n").expect("list");
    let facts = project.join("facts.json");
    for (key, getters) in [
        ("lombok.addLombokGeneratedAnnotation", 1),
        ("lombok.accessors.chain", 0),
    ] {
        let config = [b"# caf\xe9\n".as_slice(), key.as_bytes(), b" = true\n"].concat();
        std::fs::write(project.join("lombok.config"), config).expect("config");
        assert!(engine(&project, &list, &facts).status.success());
        assert_eq!(
            json(&facts)["callables"].as_array().map(Vec::len),
            Some(getters),
            "{key}"
        );
    }
    let _ = std::fs::remove_dir_all(project);
}

/// A `lombok.config` above the project is not the project's.
#[test]
fn no_lombok_config_is_read_above_the_project() {
    let above = scratch("design-facts-above");
    let project = above.join("project");
    std::fs::create_dir_all(project.join("src")).expect("folder");
    let source = "import lombok.Getter;\n@Getter class Box {\n  private int size;\n}\n";
    std::fs::write(project.join("src/Box.java"), source).expect("source");
    std::fs::write(above.join("lombok.config"), "lombok.accessors.fluent = true\n").expect("config");
    let list = project.join("files.txt");
    std::fs::write(&list, "src/Box.java\n").expect("list");
    let facts = project.join("facts.json");
    assert!(engine(&project, &list, &facts).status.success());
    assert_eq!(json(&facts)["callables"][0]["name"], "getSize");
    let _ = std::fs::remove_dir_all(above);
}
