//! The `spring-arch` subcommand against ArchUnit. `expected/spring-arch.json` is what the real ArchRules (ArchUnit
//! 1.5.1, `engine/parity/spring-arch/archunit`) wrote for the class files of `fixtures/spring-arch-classes/main`, `unit` and
//! `other` (the test directories), with the stubs of `fixtures/spring-arch-classes/stubs` on the class path and the role markers of
//! `fixtures/spring-arch/roles.txt`; both come from
//! `parity/spring-arch/archrules-expected.py`. Only the rules the engine ports so far are compared (`PORTED`): the
//! file also holds the rows of the rules still left to ArchUnit.
//! A class path without the stubs has no `ApplicationContext`, so ArchRules finds no Spring and the engine reports
//! no root and no Spring rows; the jMolecules and contract rows do not need Spring
//! (`expected/spring-arch-no-spring.json` is ArchRules' output for that run).
//! `KNOWN_DIFFERENCES` are rows only the engine reports, because of an ArchRules defect the engine does not copy.
//! `KNOWN_OMISSIONS` are ArchRules rows the engine leaves out because they are false positives.
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

const PORTED: [&str; 18] = [
    "spring-layout",
    "spring-feature-boundary",
    "spring-shared-pure",
    "spring-controller-repository",
    "spring-controller-controller",
    "spring-controller-entity",
    "spring-service-web",
    "spring-repository-service",
    "ddd-aggregate-reference",
    "ddd-foreign-entity",
    "ddd-value-object-reference",
    "contract-infrastructure-type",
    "spring-test-placement",
    "spring-no-dirties-context",
    "spring-typed-request-field",
    "spring-unmapped-exception",
    "spring-scope-capture",
    "spring-request-state",
];

/// The default-package `Flow` of the fixture is a list, but ArchRules' class path holds its own default-package
/// `Flow` first, so `Class.forName("Flow")` loads the rule class and ArchRules misses the list.
const KNOWN_DIFFERENCES: [(&str, &str, &str); 1] = [(
    "spring-request-state",
    "ShadowedHolder",
    "flow:add:RequestContextHolder.getRequestAttributes()",
)];

/// `OuterHolder` only nests a `@SpringBootTest` class without tests, which is a fixture and not a test.
const KNOWN_OMISSIONS: [(&str, &str); 1] = [("spring-test-placement", "shop.tests.OuterHolder")];

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures")
}

/// What the engine writes for the committed classes: with the stubs on the class path or without.
fn engine(with_stubs: bool) -> Value {
    static RUNS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let run = RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let out = std::env::temp_dir().join(format!(
        "nitpicker-engine-spring-arch-{}-{run}.json",
        std::process::id()
    ));
    let classes = fixtures().join("spring-arch-classes");
    let mut command = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    command
        .arg("spring-arch")
        .arg(&out)
        .arg(classes.join("main"))
        .arg(classes.join("unit"))
        .arg(classes.join("other"));
    if with_stubs {
        command.arg("--classpath").arg(classes.join("stubs"));
    }
    command
        .arg("--roles")
        .arg(fixtures().join("spring-arch").join("roles.txt"));
    let status = command.status().expect("engine runs");
    assert!(status.success());
    let report = std::fs::read_to_string(&out).expect("report");
    let _ = std::fs::remove_file(&out);
    serde_json::from_str(&report).expect("json")
}

fn ported(report: &Value) -> Vec<Value> {
    report["violations"]
        .as_array()
        .expect("violations")
        .iter()
        .filter(|row| PORTED.contains(&row["rule"].as_str().expect("rule")))
        .cloned()
        .collect()
}

#[test]
fn ported_rows_equal_archunits() {
    let expected: Value = serde_json::from_str(
        &std::fs::read_to_string(fixtures().join("../expected/spring-arch.json")).expect("expected"),
    )
    .expect("json");
    let found = engine(true);
    assert_eq!(found["root"], expected["root"]);
    assert_eq!(found["root"], "shop");
    let (found, mut expected) = (ported(&found), ported(&expected));
    // Every ported rule is exercised, so an empty comparison cannot pass.
    for rule in PORTED {
        assert!(
            expected.iter().any(|row| row["rule"] == rule),
            "no expected row for {rule}"
        );
    }
    let known = |row: &Value| {
        KNOWN_DIFFERENCES
            .iter()
            .any(|(rule, class, detail)| row["rule"] == *rule && row["className"] == *class && row["detail"] == *detail)
    };
    assert!(!expected.iter().any(known));
    let omitted = |row: &Value| {
        KNOWN_OMISSIONS
            .iter()
            .any(|(rule, class)| row["rule"] == *rule && row["className"] == *class)
    };
    assert_eq!(
        expected.iter().filter(|row| omitted(row)).count(),
        KNOWN_OMISSIONS.len()
    );
    expected.retain(|row| !omitted(row));
    assert_eq!(found.iter().filter(|row| known(row)).count(), KNOWN_DIFFERENCES.len());
    let found: Vec<Value> = found.into_iter().filter(|row| !known(row)).collect();
    assert_eq!(found, expected);
}

#[test]
fn no_spring_on_the_class_path_means_no_root_and_no_spring_rows() {
    let expected: Value = serde_json::from_str(
        &std::fs::read_to_string(fixtures().join("../expected/spring-arch-no-spring.json")).expect("expected"),
    )
    .expect("json");
    let found = engine(false);
    assert!(found["root"].is_null() && expected["root"].is_null());
    let found = ported(&found);
    assert!(found.iter().all(|row| {
        ["ddd-", "contract-"]
            .iter()
            .any(|prefix| row["rule"].as_str().is_some_and(|rule| rule.starts_with(prefix)))
    }));
    assert!(found.iter().any(|row| row["rule"] == "contract-infrastructure-type"));
    assert_eq!(found, ported(&expected));
}

#[test]
fn a_roles_file_that_cannot_be_read_fails_the_run_as_archrules_does() {
    let out = std::env::temp_dir().join(format!(
        "nitpicker-engine-spring-arch-roles-{}.json",
        std::process::id()
    ));
    let classes = fixtures().join("spring-arch-classes");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg("spring-arch")
        .arg(&out)
        .arg(classes.join("main"))
        .arg(classes.join("unit"))
        .args(["--roles", "no-such-roles-file.txt"])
        .output()
        .expect("engine runs");
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("no-such-roles-file.txt"));
    assert!(!out.exists());
}
