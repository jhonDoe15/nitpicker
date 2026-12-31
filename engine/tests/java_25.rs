//! The Java 25 forms, statements before `super(...)` or `this(...)` and `import module`, give the findings the older
//! spelling of the same code gives.
use serde_json::Value;
use std::process::Command;

const RULES: &str = "UnusedMethod,CollectionIncompatibleType,PrivateConstructorForUtilityClass";

const LATE: &str = "import module java.base;

public class Late extends Base {
    private final List<String> names;

    Late(String label) {
        var size = label.length();
        super(size);
        this.names = new ArrayList<>();
    }

    private Late(int unused) {
        var text = String.valueOf(unused);
        this(text);
    }

    public Late() {
        var fallback = 1;
        this(fallback);
    }

    boolean has(Integer id) {
        return names.contains(id);
    }
}

class Base {
    Base(int size) {}
}
";

fn report(name: &str, source: &str) -> Value {
    let folder = std::env::temp_dir().join(format!("nitpicker-engine-java25-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("folder");
    std::fs::write(folder.join("Late.java"), source).expect("source");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .current_dir(&folder)
        .args(["java", "Late.java", "--rules", RULES])
        .output()
        .expect("engine runs");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let _ = std::fs::remove_dir_all(folder);
    serde_json::from_slice(&output.stdout).expect("JSON")
}

fn found(report: &Value) -> Vec<String> {
    let findings = report["findings"].as_array().expect("findings");
    let mut rules: Vec<String> = findings
        .iter()
        .map(|finding| finding["rule"].as_str().expect("rule").to_string())
        .collect();
    rules.sort();
    rules
}

#[test]
fn the_java_25_forms_are_judged_like_the_older_spelling() {
    let older = LATE
        .replace("import module java.base;", "import java.util.*;")
        .replace(
            "var size = label.length();\n        super(size);",
            "super(label.length());",
        )
        .replace(
            "var text = String.valueOf(unused);\n        this(text);",
            "this(String.valueOf(unused));",
        )
        .replace("var fallback = 1;\n        this(fallback);", "this(1);");
    let (new, old) = (report("new", LATE), report("old", &older));
    assert_eq!(found(&new), found(&old));
    assert!(found(&new).contains(&"CollectionIncompatibleType".to_string()), "{new}");
}

#[test]
fn an_import_of_an_unknown_module_hands_the_file_back() {
    let source = "import module java.sql;\n\nclass Late {}\n";
    let report = report("unknown", source);
    assert_eq!(found(&report), Vec::<String>::new());
    assert!(report["handBacks"].to_string().contains("Late.java"), "{report}");
}
