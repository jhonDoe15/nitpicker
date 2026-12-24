use std::path::PathBuf;
use std::process::Command;

fn reported(name: &str, files: &[(&str, &str)]) -> Vec<(String, u64)> {
    let root: PathBuf = std::env::temp_dir().join(format!("np-conditions-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (file, text) in files {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().expect("folder")).expect("folder");
        std::fs::write(path, text).expect("fixture");
    }
    let (list, out) = (root.join("list.txt"), root.join("out.json"));
    let names: Vec<&str> = files.iter().map(|(file, _)| *file).collect();
    std::fs::write(&list, names.join("\n")).expect("list");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["java-conditions", "--project"])
        .arg(&root)
        .arg("--files")
        .arg(&list)
        .arg("--out")
        .arg(&out)
        .status()
        .expect("engine");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    assert_eq!(report["handBacks"], serde_json::json!([]));
    let found = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(|finding| (finding["file"].as_str().expect("file").to_string(), finding["line"].as_u64().expect("line")))
        .collect();
    let _ = std::fs::remove_dir_all(&root);
    found
}

const LOAN: (&str, &str) = (
    "p/Loan.java",
    "package p;\npublic class Loan {\n  public boolean isClosed() { return true; }\n  public boolean isOverpaid() { return true; }\n  public Status getStatus() { return null; }\n  public boolean isPaid() { return true; }\n}\n",
);
const STATUS: (&str, &str) = ("p/Status.java", "package p;\npublic enum Status { ACTIVE, HELD }\n");

fn user(name: &str, body: &str) -> (String, String) {
    let text = format!(
        "package p;\nclass {name} {{\n  boolean check(Loan loan, Loan other) {{\n    return {body};\n  }}\n}}\n"
    );
    (format!("p/{name}.java"), text)
}

fn pair(name: &str, first: &str, second: &str) -> Vec<(String, u64)> {
    let (a, b) = (user("A", first), user("B", second));
    reported(name, &[LOAN, STATUS, (&a.0, &a.1), (&b.0, &b.1)])
}

fn both() -> Vec<(String, u64)> {
    vec![("p/A.java".to_string(), 4), ("p/B.java".to_string(), 4)]
}

#[test]
fn the_same_decision_in_two_files_is_reported_reordered_and_negated() {
    assert_eq!(pair("same", "loan.isClosed() || loan.isOverpaid()", "loan.isOverpaid() || loan.isClosed()"), both());
    assert_eq!(
        pair("negated", "loan.isClosed() || loan.isOverpaid()", "!loan.isClosed() && !loan.isOverpaid()"),
        both()
    );
    let status = "loan.getStatus() == Status.ACTIVE && !loan.isPaid()";
    assert_eq!(pair("enum", status, "!other.isPaid() && other.getStatus() == Status.ACTIVE"), both());
}

#[test]
fn different_decisions_and_other_shapes_stay_silent() {
    let first = "loan.isClosed() || loan.isOverpaid()";
    for (index, second) in [
        "loan.isClosed() && loan.isOverpaid()",
        "loan.isClosed() || loan.isPaid()",
        "loan.isClosed() || other.isOverpaid()",
        "loan.isClosed() || loan.isOverpaid() || loan == null",
        "loan == null || loan.isClosed()",
    ]
    .iter()
    .enumerate()
    {
        assert_eq!(pair(&format!("differs-{index}"), first, second), [], "{second}");
    }
    let constants = "loan.getStatus() == Status.ACTIVE || loan.getStatus() == Status.HELD";
    assert_eq!(pair("one-member", constants, constants), []);
    let library = "java.time.Duration.ZERO.isZero() || java.time.Duration.ZERO.isNegative()";
    assert_eq!(pair("library", library, library), []);
}

#[test]
fn a_method_of_the_type_that_already_answers_is_not_reported() {
    let home = (
        "p/Loan.java",
        "package p;\npublic class Loan {\n  public boolean isClosed() { return true; }\n  public boolean isOverpaid() { return true; }\n  public boolean isDone() {\n    return isClosed() || isOverpaid();\n  }\n}\n",
    );
    let a = user("A", "loan.isClosed() || loan.isOverpaid()");
    assert_eq!(reported("home", &[home, (&a.0, &a.1)]), [("p/A.java".to_string(), 4)]);
}
