use std::process::Command;

type Row = (String, String, u64, String);

fn run_engine(files: &[(&str, &str)]) -> Vec<Row> {
    static RUNS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let run = RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
        "nitpicker-spotbugs-tail-nulls-{}-{run}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("dir");
    for (rel, content) in files {
        let path = root.join(rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("parent");
        }
        std::fs::write(&path, content).expect("write");
    }
    let out = root.join("report.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&root)
        .args(["--rules", "_SpotBugs", "--spotbugs-exact", "--out"])
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let prefix = format!("{}/", root.display());
    let rows = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(|finding| {
            let file = finding["file"].as_str().expect("file");
            let file = file.strip_prefix(&prefix).unwrap_or(file).to_string();
            let rule = finding["rule"].as_str().expect("rule").to_string();
            let line = finding["line"].as_u64().expect("line");
            let message = finding["message"].as_str().expect("message").to_string();
            (file, rule, line, message)
        })
        .collect();
    let _ = std::fs::remove_dir_all(&root);
    rows
}

fn null_findings(files: &[(&str, &str)]) -> Vec<Row> {
    run_engine(files)
        .into_iter()
        .filter(|(_, rule, _, _)| rule.starts_with("NP_") || rule.starts_with("RCN_"))
        .collect()
}

#[test]
fn issue_2783_try_with_resources_null_resource() {
    let source = r#"package p;
class X {
    int f;
    void tw() { int v = f; try (AutoCloseable a = null) { } catch (Exception x) { } f = v; }
    void multiline() throws Exception {
        try (AutoCloseable b = null) {
        }
    }
    void nonEmpty() { try (AutoCloseable a = null) { f = f; } catch (Exception x) { } }
    void nonNull() throws Exception { try (java.io.StringReader r = new java.io.StringReader("")) { } }
    void refResource() throws Exception {
        AutoCloseable c = null;
        try (c) { }
    }
}
"#;
    let found = null_findings(&[("p/X.java", source)]);
    assert_eq!(
        found,
        vec![
            (
                "p/X.java".to_string(),
                "RCN_REDUNDANT_NULLCHECK_OF_NULL_VALUE".to_string(),
                4,
                "Redundant nullcheck of a which is known to be null in p.X.tw()".to_string(),
            ),
            (
                "p/X.java".to_string(),
                "RCN_REDUNDANT_NULLCHECK_OF_NULL_VALUE".to_string(),
                7,
                "Redundant nullcheck of b which is known to be null in p.X.multiline()".to_string(),
            ),
            (
                "p/X.java".to_string(),
                "RCN_REDUNDANT_NULLCHECK_OF_NULL_VALUE".to_string(),
                13,
                "Redundant nullcheck of c which is known to be null in p.X.refResource()"
                    .to_string(),
            ),
        ]
    );
}

#[test]
fn issue_2756_null_field_dereferenced_in_field_initializer() {
    let source = r#"package p;
class A {
    Object o = null;
    boolean f2 = o != null & o.hashCode() > 1;
}
"#;
    let found = null_findings(&[("p/A.java", source)]);
    assert_eq!(
        found,
        vec![(
            "p/A.java".to_string(),
            "NP_ALWAYS_NULL".to_string(),
            4,
            "Null pointer dereference of A.o in new p.A()".to_string(),
        )]
    );
}

#[test]
fn issue_2756_field_initializer_variants_and_negatives() {
    let source = r#"package p;
class B {
    Object a = null;
    int h = a.hashCode();

    static Object so = null;
    static boolean sf = so != null & so.hashCode() > 1;

    Object b = null;
    int init() { b = new Object(); return 1; }
    int k = init();
    boolean afterCall = b != null & b.hashCode() > 1;

    Object c = null;
    { c = new Object(); }
    boolean afterBlock = c != null & c.hashCode() > 1;

    volatile Object v = null;
    boolean afterVolatile = v != null & v.hashCode() > 1;
}
"#;
    let found = null_findings(&[("p/B.java", source)]);
    assert_eq!(
        found,
        vec![
            (
                "p/B.java".to_string(),
                "NP_ALWAYS_NULL".to_string(),
                4,
                "Null pointer dereference of B.a in new p.B()".to_string(),
            ),
            (
                "p/B.java".to_string(),
                "NP_ALWAYS_NULL".to_string(),
                7,
                "Null pointer dereference of B.so in p.B.<static initializer for B>()".to_string(),
            ),
        ]
    );
}
