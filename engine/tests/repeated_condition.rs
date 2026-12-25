use std::path::PathBuf;
use std::process::Command;

fn reported(name: &str, files: &[(&str, &str)]) -> Vec<(String, u64)> {
    run(name, files)
        .into_iter()
        .map(|(file, line, ..)| (file, line))
        .collect()
}

fn run(name: &str, files: &[(&str, &str)]) -> Vec<(String, u64, String, String)> {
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
        .args(["java-repeats", "--lombok", "--project"])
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
        .map(|finding| {
            let text = |key: &str| finding[key].as_str().expect("text").to_string();
            (
                text("file"),
                finding["line"].as_u64().expect("line"),
                text("message"),
                finding["data"]["subject"].as_str().expect("subject").to_string(),
            )
        })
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
    assert_eq!(
        pair(
            "same",
            "loan.isClosed() || loan.isOverpaid()",
            "loan.isOverpaid() || loan.isClosed()"
        ),
        both()
    );
    assert_eq!(
        pair(
            "negated",
            "loan.isClosed() || loan.isOverpaid()",
            "!loan.isClosed() && !loan.isOverpaid()"
        ),
        both()
    );
    let status = "loan.getStatus() == Status.ACTIVE && !loan.isPaid()";
    assert_eq!(
        pair("enum", status, "!other.isPaid() && other.getStatus() == Status.ACTIVE"),
        both()
    );
}

#[test]
fn the_subject_is_the_same_however_and_wherever_the_condition_is_written() {
    let status = "loan.getStatus() == Status.ACTIVE && !loan.isPaid()";
    let turned = "!(other.isPaid() || other.getStatus() != Status.ACTIVE)";
    let (a, b) = (user("A", status), user("B", turned));
    let here = run("subject", &[LOAN, STATUS, (&a.0, &a.1), (&b.0, &b.1)]);
    let moved = |file: (&str, &str)| {
        (
            file.0.replace("p/", "q/r/"),
            file.1.replace("package p;", "package q.r;"),
        )
    };
    let files = [moved(LOAN), moved(STATUS), moved((&a.0, &a.1)), moved((&b.0, &b.1))];
    let files: Vec<(&str, &str)> = files
        .iter()
        .map(|(file, text)| (file.as_str(), text.as_str()))
        .collect();
    let subjects: Vec<String> = here
        .into_iter()
        .chain(run("moved", &files))
        .map(|found| found.3)
        .collect();
    assert_eq!(subjects, vec![subjects[0].clone(); 4]);
    assert!(subjects[0].starts_with("Loan "), "{}", subjects[0]);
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

const STATES: (&str, &str) = (
    "p/States.java",
    "package p;\nclass States {\n  static final Status TARGET = Status.ACTIVE;\n  static final Status OTHER = Status.HELD;\n}\n",
);

#[test]
fn a_field_holding_an_enum_value_is_not_a_constant_and_changing_receivers_stay_silent() {
    for (index, condition) in [
        "loan.getStatus() == States.TARGET || loan.isPaid()",
        "loan.next().isClosed() || loan.next().isPaid()",
    ]
    .iter()
    .enumerate()
    {
        let (a, b) = (user("A", condition), user("B", condition));
        assert_eq!(
            reported(
                &format!("unfixed-{index}"),
                &[LOAN, STATUS, STATES, (&a.0, &a.1), (&b.0, &b.1)]
            ),
            []
        );
    }
}

#[test]
fn a_statically_imported_constant_matches_a_qualified_one() {
    let a = user("A", "loan.getStatus() == Status.ACTIVE || loan.isPaid()");
    let b = user("B", "loan.getStatus() == ACTIVE || loan.isPaid()");
    let imported =
        b.1.replace("package p;\n", "package p;\nimport static p.Status.ACTIVE;\n");
    let found = reported("imported", &[LOAN, STATUS, (&a.0, &a.1), (&b.0, &imported)]);
    assert_eq!(found, [("p/A.java".to_string(), 4), ("p/B.java".to_string(), 5)]);
}

#[test]
fn a_type_declared_twice_is_not_one_type() {
    let copy = ("other/p/Loan.java", LOAN.1);
    let (a, b) = (
        user("A", "loan.isClosed() || loan.isPaid()"),
        user("B", "loan.isClosed() || loan.isPaid()"),
    );
    assert_eq!(reported("twice", &[LOAN, copy, (&a.0, &a.1), (&b.0, &b.1)]), []);
}

fn home(method: &str) -> String {
    format!(
        "package p;\nimport javax.persistence.GeneratedValue;\npublic class Loan {{\n  @GeneratedValue long id;\n  public boolean isClosed() {{ return true; }}\n  public boolean isOverpaid() {{ return true; }}\n  {method}\n}}\n"
    )
}

#[test]
fn the_advice_keeps_the_direction_and_names_only_a_method_the_caller_can_reach() {
    let a = user("A", "loan.isClosed() || loan.isOverpaid()");
    let advice = |name: &str, method: &str| {
        let loan = home(method);
        let found = run(name, &[("p/Loan.java", &loan), (&a.0, &a.1)]);
        found
            .into_iter()
            .map(|(_, _, message, _)| message)
            .collect::<Vec<_>>()
            .join(" ")
    };
    let opposite = advice(
        "opposite",
        "public boolean isOpen() {\n    // why\n    return !isClosed() && !isOverpaid();\n  }",
    );
    assert!(
        opposite.contains("`Loan.isOpen()` in p/Loan.java decides the opposite"),
        "{opposite}"
    );
    let wrapped = advice(
        "wrapped",
        "public boolean isOpen() {\n    return !(isClosed() || isOverpaid());\n  }",
    );
    assert!(wrapped.contains("decides the opposite"), "{wrapped}");
    let hidden = advice(
        "hidden",
        "private boolean done() {\n    return (isClosed() || isOverpaid());\n  }",
    );
    assert!(
        hidden.contains("`Loan.done()` in p/Loan.java answers it but cannot be called"),
        "{hidden}"
    );
}

#[test]
fn lombok_getters_are_read() {
    let loan = (
        "p/Loan.java",
        "package p;\nimport lombok.Getter;\n@Getter\npublic class Loan {\n  private boolean closed;\n  private boolean paid;\n}\n",
    );
    let (a, b) = (
        user("A", "loan.isClosed() || loan.isPaid()"),
        user("B", "loan.isClosed() || loan.isPaid()"),
    );
    assert_eq!(reported("lombok", &[loan, (&a.0, &a.1), (&b.0, &b.1)]), both());
}
