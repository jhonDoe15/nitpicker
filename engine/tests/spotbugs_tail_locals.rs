//! Regression tests for SpotBugs `SA_LOCAL_SELF_ASSIGNMENT` on compound assignments and increments (#2779).
use std::process::Command;

fn run_self_assignment(name: &str, java: &str) -> Vec<(String, u64, String, u64)> {
    static RUNS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let run = RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "nitpicker-spotbugs-tail-locals-{name}-{}-{run}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let pkg = dir.join("p");
    std::fs::create_dir_all(&pkg).expect("temp dir");
    let source = pkg.join("X.java");
    std::fs::write(&source, java).expect("write java");
    let out = dir.join("out.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine")).args(["--format", "legacy"])
        .arg(&dir)
        .args(["--rules", "_SpotBugs", "--spotbugs-exact", "--out"])
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success(), "engine failed for {name}");
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_dir_all(&dir);
    let mut rows: Vec<(String, u64, String, u64)> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| {
            matches!(
                finding["rule"].as_str(),
                Some("SA_LOCAL_SELF_ASSIGNMENT" | "SA_LOCAL_SELF_ASSIGNMENT_INSTEAD_OF_FIELD")
            )
        })
        .map(|finding| {
            (
                finding["rule"].as_str().expect("rule").to_string(),
                finding["line"].as_u64().expect("line"),
                finding["message"].as_str().expect("message").to_string(),
                finding["priority"].as_u64().unwrap_or(0),
            )
        })
        .collect();
    rows.sort();
    rows
}

#[test]
fn issue_2779_reproducers_report_sa_local_self_assignment() {
    let java = r#"package p;
public class X {
    void m11(int[] a) { int x = 0; x = x += 1; }
    void m12(int[] a) { int x = 0; x = x -= 1; }
    void m14(int[] a) { int x = 0; x = x++; }
    void m15(int[] a) { int x = 0; x = (x += 1); }
}
"#;
    let found: Vec<(String, u64, String)> = run_self_assignment("issue_2779", java)
        .into_iter()
        .map(|(rule, line, message, _)| (rule, line, message))
        .collect();
    assert_eq!(
        found,
        vec![
            (
                "SA_LOCAL_SELF_ASSIGNMENT".to_string(),
                3,
                "Self assignment of x in p.X.m11(int[])".to_string()
            ),
            (
                "SA_LOCAL_SELF_ASSIGNMENT".to_string(),
                4,
                "Self assignment of x in p.X.m12(int[])".to_string()
            ),
            (
                "SA_LOCAL_SELF_ASSIGNMENT".to_string(),
                5,
                "Self assignment of x in p.X.m14(int[])".to_string()
            ),
            (
                "SA_LOCAL_SELF_ASSIGNMENT".to_string(),
                6,
                "Self assignment of x in p.X.m15(int[])".to_string()
            ),
        ]
    );
}

#[test]
fn compound_and_increment_variants_match_javac_load_store_bytecode() {
    let java = r#"package p;
public class X {
    void preInc(int[] a) { int x = 0; x = ++x; }
    void postDec(int[] a) { int x = 0; x = x--; }
    void preDec(int[] a) { int x = 0; x = --x; }
    void bigConst(int[] a) { int x = 0; x = x += 40000; }
    void shortAdd() { short x = 0; x = x += 1; }
    void bytePreInc() { byte x = 0; x = ++x; }
    void charPreDec() { char x = 'a'; x = --x; }
    void parens() { int x = 0; (x) = ((x++)); }
    void forUpdate() { int x = 0; for (int i = 0; i < 3; x = x += 1) { i++; } }
}
"#;
    let found: Vec<(String, u64, String)> = run_self_assignment("variants", java)
        .into_iter()
        .map(|(rule, line, message, _)| (rule, line, message))
        .collect();
    assert_eq!(
        found,
        vec![
            (
                "SA_LOCAL_SELF_ASSIGNMENT".to_string(),
                3,
                "Self assignment of x in p.X.preInc(int[])".to_string()
            ),
            (
                "SA_LOCAL_SELF_ASSIGNMENT".to_string(),
                4,
                "Self assignment of x in p.X.postDec(int[])".to_string()
            ),
            (
                "SA_LOCAL_SELF_ASSIGNMENT".to_string(),
                5,
                "Self assignment of x in p.X.preDec(int[])".to_string()
            ),
            (
                "SA_LOCAL_SELF_ASSIGNMENT".to_string(),
                6,
                "Self assignment of x in p.X.bigConst(int[])".to_string()
            ),
            (
                "SA_LOCAL_SELF_ASSIGNMENT".to_string(),
                7,
                "Self assignment of x in p.X.shortAdd()".to_string()
            ),
            (
                "SA_LOCAL_SELF_ASSIGNMENT".to_string(),
                8,
                "Self assignment of x in p.X.bytePreInc()".to_string()
            ),
            (
                "SA_LOCAL_SELF_ASSIGNMENT".to_string(),
                9,
                "Self assignment of x in p.X.charPreDec()".to_string()
            ),
            (
                "SA_LOCAL_SELF_ASSIGNMENT".to_string(),
                10,
                "Self assignment of x in p.X.parens()".to_string()
            ),
            (
                "SA_LOCAL_SELF_ASSIGNMENT".to_string(),
                11,
                "Self assignment of x in p.X.forUpdate()".to_string()
            ),
        ]
    );
}

#[test]
fn non_load_store_forms_are_not_reported() {
    let java = r#"package p;
public class X {
    void mulConst() { int x = 0; x = x *= 2; }
    void addVar(int y) { int x = 0; x = x += y; }
    void addLongConst() { int x = 0; x = x += 1L; }
    void addDoubleConst() { int x = 0; x = x += 1.0; }
    void longOps() { long x = 0; x = x += 1; x = x++; x = ++x; }
    void doubleOps() { double x = 0; x = x++; x = ++x; }
    void floatOps() { float x = 0; x = x++; x = ++x; }
    void shortPostInc() { short x = 0; x = x++; }
    void bytePostDec() { byte x = 0; x = x--; }
    void charPostInc() { char x = 'a'; x = x++; }
    void stringConcat() { String s = ""; s = s += "a"; }
    void boxedOps(Integer x) { x = x++; x = ++x; x = x += 1; }
    int usedValue() { int x = 0; int y = (x = x += 1); int z = (x = x++); return y + z; }
    void otherVar(int y) { int x = 0; x = y += 1; x = y++; }
}
"#;
    let found = run_self_assignment("negatives", java);
    assert!(found.is_empty(), "expected no findings, got {found:?}");
}

#[test]
fn field_shadowing_and_parameter_priority() {
    let java = r#"package p;
public class X {
    int f;
    void shadow(int f) { f = f += 1; }
    void paramIinc(int x) { x = x++; }
    void paramBig(int x) { x = x += 40000; }
    void paramShort(short x) { x = ++x; }
}
"#;
    let found = run_self_assignment("field_and_priority", java);
    assert_eq!(
        found,
        vec![
            (
                "SA_LOCAL_SELF_ASSIGNMENT".to_string(),
                5,
                "Self assignment of x in p.X.paramIinc(int)".to_string(),
                1
            ),
            (
                "SA_LOCAL_SELF_ASSIGNMENT".to_string(),
                6,
                "Self assignment of x in p.X.paramBig(int)".to_string(),
                2
            ),
            (
                "SA_LOCAL_SELF_ASSIGNMENT".to_string(),
                7,
                "Self assignment of x in p.X.paramShort(short)".to_string(),
                2
            ),
            (
                "SA_LOCAL_SELF_ASSIGNMENT_INSTEAD_OF_FIELD".to_string(),
                4,
                "Self assignment of f rather than assigned to field in p.X.shadow(int)".to_string(),
                1
            ),
        ]
    );
}
