use crate::engine::source::SourceFile;
use crate::engine::{FileRule, finding::Finding};
use crate::java::checkstyle::Checkstyle;
use crate::java::serial_fixtures::{covered, type_ranges};

const FIXTURE: &str = "import com.fasterxml.jackson.databind.ObjectMapper;
class NamingFixtureTest {
    static class Wire {
        private String yValue;
        public String getSKU() { return yValue; }
        public void setyValue(String yValue) { this.yValue = yValue; }
    }
    void round(ObjectMapper mapper) throws Exception {
        String json = mapper.writeValueAsString(new Wire());
    }
}
";

const THROUGH_VARIABLE: &str = "class Holder {
    static class Wire {
        public void setyValue(String yValue) { }
    }
    void round(ObjectMapper mapper) throws Exception {
        Wire wire = new Wire();
        mapper.writeValueAsString(wire);
    }
}
";

const UNUSED: &str = "class Holder {
    static class Wire {
        public void setyValue(String yValue) { }
    }
    void round() { new Wire(); }
}
";

const QUALIFIER: &str = "class Holder {
    static class NotSerial { private String cValue; }
    void other(ObjectMapper m) throws Exception { m.writeValueAsString(Holder.helper()); }
    static String helper() { return \"\"; }
}
";

const NESTED: &str = "class Fixture {
    static class Outer {
        private String oValue;
        static class Prod {
            private String pValue;
        }
    }
    void round(ObjectMapper m) throws Exception { m.writeValueAsString(new Outer()); }
}
";

const RECORD: &str = "class Fixture {
    record Wire(String sku, String yValue) {}
    void round(ObjectMapper m) throws Exception { m.writeValueAsString(new Wire(\"s\", \"y\")); }
}
";

fn file(path: &str, text: &str) -> SourceFile {
    let tree = crate::engine::runner::parse_text(text, &crate::java::Java).expect("parses");
    let names = crate::java::grammar::names::escaped(text, &tree);
    SourceFile {
        path: path.to_string(),
        text: text.to_string(),
        tree,
        names,
        lone_returns: Vec::new(),
        above: Default::default(),
        patterns: Default::default(),
    }
}

fn naming_findings(path: &str, text: &str) -> Vec<Finding> {
    let file = file(path, text);
    let mut found = Vec::new();
    for rule in crate::java::naming::rules() {
        rule.check(&file, &mut found);
    }
    Checkstyle.check(&file, &mut found);
    found.retain(|finding| finding.rule.contains("Name") || finding.rule.contains(".naming."));
    found
}

#[test]
fn serialized_test_type_is_covered_and_its_host_is_not() {
    let ranges = type_ranges(&file("src/test/java/NamingFixtureTest.java", FIXTURE));
    assert!(covered(&ranges, 4) && covered(&ranges, 6));
    assert!(!covered(&ranges, 2) && !covered(&ranges, 9));
}

#[test]
fn variable_of_the_type_counts() {
    let ranges = type_ranges(&file("app/src/test/java/Holder.java", THROUGH_VARIABLE));
    assert!(covered(&ranges, 3));
    assert!(!covered(&ranges, 1));
}

#[test]
fn record_fixture_counts() {
    let ranges = type_ranges(&file("src/test/java/Fixture.java", RECORD));
    assert!(covered(&ranges, 2));
    assert!(!covered(&ranges, 3));
}

#[test]
fn unserialized_type_is_not_covered() {
    assert!(!covered(&type_ranges(&file("src/test/java/Holder.java", UNUSED)), 3));
}

#[test]
fn qualifier_of_a_serialized_call_does_not_cover_its_host() {
    let ranges = type_ranges(&file("src/test/java/Holder.java", QUALIFIER));
    assert!(!covered(&ranges, 2));
}

#[test]
fn production_type_nested_in_a_fixture_still_reports() {
    let ranges = type_ranges(&file("src/test/java/Fixture.java", NESTED));
    assert!(covered(&ranges, 3));
    assert!(!covered(&ranges, 6));
}

#[test]
fn production_source_is_never_covered() {
    let ranges = type_ranges(&file("src/main/java/NamingFixtureTest.java", FIXTURE));
    assert!(ranges.is_empty());
}

#[test]
fn test_fixture_names_are_not_reported() {
    let found = naming_findings("src/test/java/NamingFixtureTest.java", FIXTURE);
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn production_dto_names_are_still_reported() {
    let found = naming_findings("src/main/java/NamingFixtureTest.java", FIXTURE);
    assert!(
        found.iter().any(|f| f.rule == "ParameterName" && f.line == 6),
        "{found:?}"
    );
    assert!(
        found.iter().any(|f| f.rule.contains("GoogleNonConstantFieldNameCheck")),
        "{found:?}"
    );
    assert!(
        found.iter().any(|f| f.rule.contains("AbbreviationAsWordInNameCheck")),
        "{found:?}"
    );
}

#[test]
fn production_type_nested_in_a_fixture_keeps_its_names_reported() {
    let found = naming_findings("src/test/java/Fixture.java", NESTED);
    assert!(
        found
            .iter()
            .any(|f| f.rule.contains("GoogleNonConstantFieldNameCheck") && f.line == 5),
        "{found:?}"
    );
    assert!(found.iter().all(|f| f.line != 3), "{found:?}");
}

#[test]
fn every_test_source_set_counts() {
    for folder in [
        "src/integrationTest/java",
        "app/src/testFixtures/java",
        "src/e2eTest/kotlin",
        "src/it/java",
    ] {
        assert!(
            naming_findings(&format!("{folder}/NamingFixtureTest.java"), FIXTURE).is_empty(),
            "{folder}"
        );
    }
    for folder in ["src/commit/java", "src/latest/java", "integrationTest/java"] {
        assert!(
            !naming_findings(&format!("{folder}/NamingFixtureTest.java"), FIXTURE).is_empty(),
            "{folder}"
        );
    }
}
