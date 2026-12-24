use serde_json::Value;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static PROJECTS: AtomicUsize = AtomicUsize::new(0);

fn reported(case: &str, body: &str) -> usize {
    let project = PROJECTS.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
        "nitpicker-mocked-{}-{project}-{case}",
        std::process::id()
    ));
    let folder = root.join("src/test/java");
    std::fs::create_dir_all(&folder).expect("folder");
    let text = format!(
        "class ServiceTest {{\n  @Mock Repository repository;\n  @InjectMocks Service service;\n  \
         @Test void it() {{\n{body}\n  }}\n}}\n"
    );
    std::fs::write(folder.join("ServiceTest.java"), text).expect("test");
    let list = root.join("files");
    std::fs::write(&list, "src/test/java/ServiceTest.java\n").expect("list");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["mock-assertions", "--root"])
        .arg(&root)
        .arg("--files")
        .arg(&list)
        .output()
        .expect("engine");
    std::fs::remove_dir_all(&root).expect("cleanup");
    let report: Value = serde_json::from_slice(&output.stdout).expect("report");
    report["findings"].as_array().expect("findings").len()
}

#[test]
fn an_assertion_on_a_mock_is_reported() {
    for (case, body) in [
        (
            "default",
            "service.refresh(7);\nassertFalse(repository.exists(7));",
        ),
        (
            "local",
            "boolean found = repository.exists(7);\nassertFalse(found, \"gone\");",
        ),
        (
            "stubbed",
            "when(repository.find(7)).thenReturn(order);\nservice.refresh(7);\n\
             assertEquals(order, repository.find(7));",
        ),
        (
            "local-mock",
            "Clock clock = mock(Clock.class);\nassertThat(clock.millis()).isEqualTo(0L);",
        ),
    ] {
        assert_eq!(reported(case, body), 1, "{case}");
    }
}

#[test]
fn an_assertion_production_code_can_change_is_silent() {
    for (case, body) in [
        (
            "produced",
            "assertEquals(service.load(7), repository.find(7));",
        ),
        ("real", "assertFalse(service.exists(7));"),
        (
            "mutable-result",
            "when(repository.items()).thenReturn(items);\nservice.add(7);\n\
             assertEquals(1, repository.items());",
        ),
        (
            "answer",
            "when(repository.find(7)).thenAnswer(call -> 1);\nassertNull(repository.find(7));",
        ),
        ("chain", "assertNull(repository.find(7).status());"),
        (
            "reassigned",
            "repository = new Fake();\nassertFalse(repository.exists(7));",
        ),
        (
            "shadowed",
            "Repository repository = new Fake();\nassertFalse(repository.exists(7));",
        ),
    ] {
        assert_eq!(reported(case, body), 0, "{case}");
    }
}

#[test]
fn a_name_that_is_real_in_one_nested_class_is_silent() {
    let body = "assertFalse(service.exists(7));\n}\n  @Nested class Other {\n  @Mock Service service;\n  \
                @Test void other() { run();";
    assert_eq!(reported("nested", body), 0);
}

#[test]
fn anything_the_rule_does_not_understand_silences_the_test() {
    for (case, last) in [
        ("helper", "checkTotal(service);"),
        (
            "condition",
            "if (service.n() != 3) throw new AssertionError();",
        ),
        ("bdd", "then(service.n()).isEqualTo(3);"),
        (
            "argument",
            "assertEquals(\"v\", repository.get(service.key()));",
        ),
        (
            "produced-stub",
            "when(this.repository.exists(7)).thenReturn(service.n());",
        ),
        (
            "message",
            "assertEquals(MESSAGE, repository.name(), service.name());",
        ),
        ("handed", "stub(repository, 3);"),
    ] {
        let body = format!("assertFalse(repository.exists(7));\n{last}");
        assert_eq!(reported(case, &body), 0, "{case}");
    }
    let resource =
        "try (Repository repository = service.open()) {\n  assertNull(repository.name());\n}";
    assert_eq!(reported("resource", resource), 0);
}

#[test]
fn production_values_reaching_a_mock_silence_the_test() {
    for (case, last) in [
        (
            "checker",
            "Checker checker = new Checker();\nchecker.check(service);",
        ),
        (
            "chain",
            "when(repository.count()).thenReturn(0).thenReturn(service.total());",
        ),
        ("helper-instance", "fixtures.stubCount(repository);"),
        ("own-method", "this.stubCount(repository);"),
        (
            "key",
            "String key = service.key(1);\nassertEquals(\"v\", repository.get(key));",
        ),
        (
            "other-verify",
            "service.run();\nassertNull(repository.find(99L));\nverify(repository).find(1L);",
        ),
    ] {
        let body = format!("assertFalse(repository.exists(7));\n{last}");
        assert_eq!(reported(case, &body), 0, "{case}");
    }
}
