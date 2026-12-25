//! Regression tests for SpotBugs ME_ENUM_FIELD_SETTER tail issue #2730 (stores inside and after `switch`).
use std::collections::BTreeSet;
use std::process::Command;

type Row = (String, String, u64, String);

fn run_spotbugs(name: &str, files: &[(&str, &str)]) -> BTreeSet<Row> {
    static RUNS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let run = RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("nitpicker-sb-enums-{name}-{}-{run}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp dir");
    for (rel, content) in files {
        let path = dir.join(rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("create parent dir");
        }
        std::fs::write(&path, content).expect("write java file");
    }
    let out = dir.with_extension("json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&dir)
        .args(["--rules", "_SpotBugs", "--spotbugs-exact", "--out"])
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success(), "engine failed for {name}");
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_file(&out);
    let _ = std::fs::remove_dir_all(&dir);
    let prefix = format!("{}/", dir.display());
    report["findings"]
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
        .collect()
}

fn setters(rows: &BTreeSet<Row>) -> BTreeSet<Row> {
    rows.iter()
        .filter(|row| row.1 == "ME_ENUM_FIELD_SETTER")
        .cloned()
        .collect()
}

#[test]
fn classic_switch_fallthrough_and_breaks() {
    let src = r#"package p;
public enum E {
    A;
    private int f, g, h;

    public void fallthrough(int a, int k) {
        switch (k) {
            case 1: f = a;
            case 2: g = a;
        }
        h = a;
    }

    public void breakFirst(int a, int k) {
        switch (k) {
            case 1: f = a; break;
            case 2: g = a;
        }
        h = a;
    }

    public void breakLast(int a, int k) {
        switch (k) {
            case 1: f = a;
            case 2: g = a; break;
        }
        h = a;
    }

    public void singleBreakInBlock(int a, int k) {
        switch (k) {
            case 1: { f = a; break; }
        }
        h = a;
    }

    public void labeledBreak(int a, int k) {
        lbl: switch (k) {
            case 1: f = a; break lbl;
        }
        h = a;
    }

    public void emptySwitch(int a, int k) {
        switch (k) {}
        f = a;
    }

    public void breakBeforeEmptyDefault(int a, int k) {
        switch (k) {
            case 1: break;
            default:
        }
        f = a;
    }
}
"#;
    let found = setters(&run_spotbugs("classic", &[("p/E.java", src)]));
    let expected: BTreeSet<Row> = [
        (
            "p/E.java",
            "ME_ENUM_FIELD_SETTER",
            8,
            "p.E.fallthrough(int, int) unconditionally sets the field f",
        ),
        (
            "p/E.java",
            "ME_ENUM_FIELD_SETTER",
            9,
            "p.E.fallthrough(int, int) unconditionally sets the field g",
        ),
        (
            "p/E.java",
            "ME_ENUM_FIELD_SETTER",
            11,
            "p.E.fallthrough(int, int) unconditionally sets the field h",
        ),
        (
            "p/E.java",
            "ME_ENUM_FIELD_SETTER",
            16,
            "p.E.breakFirst(int, int) unconditionally sets the field f",
        ),
        (
            "p/E.java",
            "ME_ENUM_FIELD_SETTER",
            24,
            "p.E.breakLast(int, int) unconditionally sets the field f",
        ),
        (
            "p/E.java",
            "ME_ENUM_FIELD_SETTER",
            25,
            "p.E.breakLast(int, int) unconditionally sets the field g",
        ),
        (
            "p/E.java",
            "ME_ENUM_FIELD_SETTER",
            27,
            "p.E.breakLast(int, int) unconditionally sets the field h",
        ),
        (
            "p/E.java",
            "ME_ENUM_FIELD_SETTER",
            32,
            "p.E.singleBreakInBlock(int, int) unconditionally sets the field f",
        ),
        (
            "p/E.java",
            "ME_ENUM_FIELD_SETTER",
            34,
            "p.E.singleBreakInBlock(int, int) unconditionally sets the field h",
        ),
        (
            "p/E.java",
            "ME_ENUM_FIELD_SETTER",
            39,
            "p.E.labeledBreak(int, int) unconditionally sets the field f",
        ),
        (
            "p/E.java",
            "ME_ENUM_FIELD_SETTER",
            46,
            "p.E.emptySwitch(int, int) unconditionally sets the field f",
        ),
    ]
    .into_iter()
    .map(|(f, r, l, m)| (f.to_string(), r.to_string(), l, m.to_string()))
    .collect();
    assert_eq!(found, expected);
}

#[test]
fn arrow_switch_and_switch_expressions() {
    let src = r#"package p;
public enum E {
    A;
    private int f, g, h;

    public void arrowTwo(int a, int k) {
        switch (k) {
            case 1 -> f = a;
            case 2 -> g = a;
        }
        h = a;
    }

    public void arrowOne(int a, int k) {
        switch (k) {
            case 1 -> f = a;
        }
        h = a;
    }

    public void exprSingle(int a, int k) {
        int y = switch (k) {
            default -> a;
        };
        f = y;
    }

    public void exprAssign(int a, int k) {
        f = switch (k) {
            default -> a;
        };
    }

    public void exprTwoWithStore(int a, int k) {
        int y = switch (k) {
            case 1 -> { f = a; yield a; }
            default -> 0;
        };
        g = a;
    }

    public void exprYieldSingle(int a, int k) {
        int y = switch (k) {
            default -> { f = a; yield a; }
        };
        g = y;
    }
}
"#;
    let found = setters(&run_spotbugs("arrow_expr", &[("p/E.java", src)]));
    let expected: BTreeSet<Row> = [
        (
            "p/E.java",
            "ME_ENUM_FIELD_SETTER",
            8,
            "p.E.arrowTwo(int, int) unconditionally sets the field f",
        ),
        (
            "p/E.java",
            "ME_ENUM_FIELD_SETTER",
            16,
            "p.E.arrowOne(int, int) unconditionally sets the field f",
        ),
        (
            "p/E.java",
            "ME_ENUM_FIELD_SETTER",
            18,
            "p.E.arrowOne(int, int) unconditionally sets the field h",
        ),
        (
            "p/E.java",
            "ME_ENUM_FIELD_SETTER",
            25,
            "p.E.exprSingle(int, int) unconditionally sets the field f",
        ),
        (
            "p/E.java",
            "ME_ENUM_FIELD_SETTER",
            29,
            "p.E.exprAssign(int, int) unconditionally sets the field f",
        ),
        (
            "p/E.java",
            "ME_ENUM_FIELD_SETTER",
            36,
            "p.E.exprTwoWithStore(int, int) unconditionally sets the field f",
        ),
        (
            "p/E.java",
            "ME_ENUM_FIELD_SETTER",
            44,
            "p.E.exprYieldSingle(int, int) unconditionally sets the field f",
        ),
        (
            "p/E.java",
            "ME_ENUM_FIELD_SETTER",
            46,
            "p.E.exprYieldSingle(int, int) unconditionally sets the field g",
        ),
    ]
    .into_iter()
    .map(|(f, r, l, m)| (f.to_string(), r.to_string(), l, m.to_string()))
    .collect();
    assert_eq!(found, expected);
}

#[test]
fn string_enum_boxed_and_pattern_switches() {
    let src = r#"package p;
public enum E {
    A, B;
    private int f, g, h;
    private String s;

    public void stringCase(int a, String k) {
        switch (k) {
            case "x": f = a;
        }
        h = a;
    }

    public void stringEmpty(int a, String k) {
        switch (k) {}
        f = a;
    }

    public void stringDefault(int a, String k) {
        switch (k) {
            default: f = a;
        }
        h = a;
    }

    public void stringNullAndLit(int a, String k) {
        switch (k) {
            case null: f = a;
            case "x": g = a;
            default:
        }
        h = a;
    }

    public void enumSwitch(int a, E e) {
        switch (e) {
            case A: f = a;
        }
        h = a;
    }

    public void boxedSwitch(int a, Integer k) {
        switch (k) {
            case 1: f = a;
        }
        h = a;
    }

    public void patternSwitch(int a, Object o) {
        switch (o) {
            case String x: s = x;
            default: g = a;
        }
        h = a;
    }

    public void guardedPattern(int a, Object o) {
        switch (o) {
            case String x when x.isEmpty(): f = a;
            default: g = a;
        }
        h = a;
    }
}
"#;
    let found = setters(&run_spotbugs("types", &[("p/E.java", src)]));
    let expected: BTreeSet<Row> = [
        (
            "p/E.java",
            "ME_ENUM_FIELD_SETTER",
            16,
            "p.E.stringEmpty(int, String) unconditionally sets the field f",
        ),
        (
            "p/E.java",
            "ME_ENUM_FIELD_SETTER",
            21,
            "p.E.stringDefault(int, String) unconditionally sets the field f",
        ),
        (
            "p/E.java",
            "ME_ENUM_FIELD_SETTER",
            23,
            "p.E.stringDefault(int, String) unconditionally sets the field h",
        ),
        (
            "p/E.java",
            "ME_ENUM_FIELD_SETTER",
            28,
            "p.E.stringNullAndLit(int, String) unconditionally sets the field f",
        ),
        (
            "p/E.java",
            "ME_ENUM_FIELD_SETTER",
            29,
            "p.E.stringNullAndLit(int, String) unconditionally sets the field g",
        ),
        (
            "p/E.java",
            "ME_ENUM_FIELD_SETTER",
            32,
            "p.E.stringNullAndLit(int, String) unconditionally sets the field h",
        ),
        (
            "p/E.java",
            "ME_ENUM_FIELD_SETTER",
            37,
            "p.E.enumSwitch(int, E) unconditionally sets the field f",
        ),
        (
            "p/E.java",
            "ME_ENUM_FIELD_SETTER",
            39,
            "p.E.enumSwitch(int, E) unconditionally sets the field h",
        ),
        (
            "p/E.java",
            "ME_ENUM_FIELD_SETTER",
            44,
            "p.E.boxedSwitch(int, Integer) unconditionally sets the field f",
        ),
        (
            "p/E.java",
            "ME_ENUM_FIELD_SETTER",
            46,
            "p.E.boxedSwitch(int, Integer) unconditionally sets the field h",
        ),
        (
            "p/E.java",
            "ME_ENUM_FIELD_SETTER",
            51,
            "p.E.patternSwitch(int, Object) unconditionally sets the field s",
        ),
        (
            "p/E.java",
            "ME_ENUM_FIELD_SETTER",
            52,
            "p.E.patternSwitch(int, Object) unconditionally sets the field g",
        ),
        (
            "p/E.java",
            "ME_ENUM_FIELD_SETTER",
            54,
            "p.E.patternSwitch(int, Object) unconditionally sets the field h",
        ),
    ]
    .into_iter()
    .map(|(f, r, l, m)| (f.to_string(), r.to_string(), l, m.to_string()))
    .collect();
    assert_eq!(found, expected);
}

#[test]
fn switch_jumps_and_local_merges() {
    let src = r#"package p;
public enum E {
    A;
    private int f, g;

    public void selectorJump(int a, boolean b) {
        switch (b ? 1 : 2) {
            case 1: f = a;
        }
        g = a;
    }

    public void caseIfJump(int a, int k, boolean b) {
        switch (k) {
            case 1: if (b) {}
            case 2: f = a;
        }
        g = a;
    }

    public void reassignedInCase(int a, int k) {
        switch (k) {
            case 1: a = 0;
            case 2: f = a;
        }
        g = a;
    }

    public void assignedOnlyInCase(int a, int k) {
        int b = 0;
        switch (k) {
            case 1: b = a; f = b;
            case 2: g = b;
        }
    }
}
"#;
    let found = setters(&run_spotbugs("jumps_merges", &[("p/E.java", src)]));
    let expected: BTreeSet<Row> = [(
        "p/E.java",
        "ME_ENUM_FIELD_SETTER",
        32,
        "p.E.assignedOnlyInCase(int, int) unconditionally sets the field f",
    )]
    .into_iter()
    .map(|(f, r, l, m)| (f.to_string(), r.to_string(), l, m.to_string()))
    .collect();
    assert_eq!(found, expected);
}
