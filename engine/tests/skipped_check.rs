//! `skipped-construction-check`: the reported writer next to the legitimate code that looks like it.
use serde_json::Value;
use std::fmt::Write as _;
use std::process::Command;

const CHECKED: &str = "if (n <= 0) throw new IllegalArgumentException(); this.n = n;";

fn type_of(name: &str, constructors: &str, members: &str) -> (String, String) {
    let constructors = constructors.replace("$CHECKED", CHECKED).replace("$C", name);
    (
        name.to_string(),
        format!("package p;\npublic class {name} {{\n private int n;\n {constructors}\n {members}\n}}"),
    )
}

fn types() -> Vec<(String, String)> {
    let plain = "$C(int n) { $CHECKED }";
    let set = "public void set(int n) { this.n = n; }";
    let with = |name: &str, members: &str| type_of(name, plain, members);
    vec![
        with("Reported", set),
        with(
            "Audited",
            "public void set(int n) { this.n = n; audit(); } void audit() {}",
        ),
        with(
            "Converted",
            "public void set(int n) { this.n = positive(n); } int positive(int v) { return v; }",
        ),
        with("Fixed", "public void set(int x) { this.n = 10; }"),
        with("Guarded", "public void set(int n) { if (n > 0) this.n = n; }"),
        with(
            "GuardedAfter",
            "public void set(int n) { this.n = n; if (n <= 0) throw new IllegalStateException(); }",
        ),
        with("Asserted", "public void set(int n) { assert n > 0; this.n = n; }"),
        with(
            "External",
            "public void set(int n) { Objects.checkIndex(n, 9); this.n = n; }",
        ),
        with(
            "Local",
            "public void set(int x) { int v = Math.max(x, 1); this.n = v; }",
        ),
        with(
            "Thrower",
            "public void set(int n) { this.n = n; throw new IllegalStateException(); }",
        ),
        with(
            "Copier",
            "public void set(int n) { Copier other = new Copier(1); other.n = n; }",
        ),
        with("Unused", "public void reset(int n) { this.n = n; }"),
        with(
            "Read",
            "public void set(int n) { this.n = n; } int get() { if (n <= 0) return 10; return n; }",
        ),
        with(
            "Ternary",
            "public void set(int n) { this.n = n; } int get() { return n > 0 ? n : 10; }",
        ),
        type_of("Branch", "$C(int n) { if (n > 0) { this.n = n; } }", set),
        type_of("Early", "$C(int n) { if (n <= 0) return; this.n = n; }", set),
        type_of("Partly", "$C(int n) { if (n <= 0) this.n = n; else this.n = 1; }", set),
        type_of("Sentinel", "$C(int n) { $CHECKED } $C() { this.n = 0; }", set),
        type_of("Empty", "$C(int n) { $CHECKED } $C() {}", set),
        type_of("Delegating", "$C(int n) { $CHECKED } $C() { this(1); }", set),
        type_of(
            "Nullable",
            "$C(Integer n) { if (n == null) throw new IllegalArgumentException(); this.n = n; }",
            set,
        ),
    ]
}

fn run(files: &[(String, String)]) -> Vec<String> {
    let work = std::env::temp_dir().join(format!("nitpicker-engine-skipped-{}", std::process::id()));
    let mut listed = Vec::new();
    for (path, source) in files {
        let file = work.join(path);
        std::fs::create_dir_all(file.parent().expect("folder")).expect("temporary folder");
        std::fs::write(file, source).expect("source");
        listed.push(path.as_str());
    }
    let list = work.join("files.txt");
    std::fs::write(&list, listed.join("\n")).expect("list");
    let out = work.join("out.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args([
            "state",
            "--language",
            "java",
            "--whole-project",
            "--skipped-checks",
            "--out",
        ])
        .arg(&out)
        .arg("--project")
        .arg(&work)
        .arg("--files")
        .arg(&list)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: Value = serde_json::from_str(&std::fs::read_to_string(&out).expect("output")).expect("json");
    std::fs::remove_dir_all(&work).expect("clean up");
    let found = report["findings"].as_array().expect("findings").iter();
    assert_eq!(report["handBacks"], Value::Array(Vec::new()));
    found
        .filter_map(|row| row["message"].as_str())
        .map(str::to_string)
        .collect()
}

#[test]
fn reports_only_the_used_writer_that_skips_the_check() {
    let mut files = Vec::new();
    let mut calls = String::new();
    for (name, source) in types() {
        if name != "Unused" {
            let _ = writeln!(calls, " void use{name}({name} it, int n) {{ it.set(n); }}");
        }
        files.push((format!("src/main/java/p/{name}.java"), source));
    }
    files.push((
        "src/main/java/p/Caller.java".to_string(),
        format!("package p;\nclass Caller {{\n{calls}}}"),
    ));
    let (name, source) = type_of(
        "TestOnly",
        "$C(int n) { $CHECKED }",
        "public void set(int n) { this.n = n; }",
    );
    files.push((format!("src/main/java/p/{name}.java"), source));
    let test = "package p;\nclass TestOnlyTest { void t() { new TestOnly(1).set(-1); } }";
    files.push(("src/test/java/p/TestOnlyTest.java".to_string(), test.to_string()));
    let (name, source) = type_of(
        "Annotated",
        "$C(int n) { $CHECKED }",
        "@Inject\n public void set(int n) { this.n = n; }",
    );
    files.push((format!("src/main/java/p/{name}.java"), source));
    let outer = "public class In { public void set(int v) { n = v; } }";
    let (name, source) = type_of("Nest", "$C(int n) { $CHECKED }", outer);
    files.push((format!("src/main/java/p/{name}.java"), source));
    let nest = "package p;\nclass NestCaller { void t(Nest.In in) { in.set(0); } }";
    files.push(("src/main/java/p/NestCaller.java".to_string(), nest.to_string()));
    let mut found = run(&files);
    found.sort();
    let message = |name: &str| format!("{name}.set stores n without the check a constructor makes: n > 0");
    assert_eq!(
        found,
        ["Annotated", "Delegating", "Empty", "Nest", "Reported"].map(message)
    );
}
