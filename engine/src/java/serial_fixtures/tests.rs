use crate::engine::source::SourceFile;
use crate::engine::{FileRule, finding::Finding};
use crate::java::checkstyle::Checkstyle;
use crate::java::serial_fixtures::line_ranges;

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

fn file(path: &str, text: &str) -> SourceFile {
    let tree = crate::engine::runner::parse_text(text, &crate::java::Java).expect("parses");
    let names = crate::java::grammar::names::escaped(text, &tree);
    SourceFile { path: path.to_string(), text: text.to_string(), tree, names, lone_returns: Vec::new() }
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
fn serialized_test_type_is_a_range() {
    let ranges = line_ranges(&file("src/test/java/NamingFixtureTest.java", FIXTURE));
    assert_eq!(ranges, vec![(3, 7)]);
}

#[test]
fn variable_of_the_type_counts() {
    let ranges = line_ranges(&file("app/src/test/java/Holder.java", THROUGH_VARIABLE));
    assert_eq!(ranges, vec![(2, 4)]);
}

#[test]
fn unserialized_type_has_no_range() {
    assert!(line_ranges(&file("src/test/java/Holder.java", UNUSED)).is_empty());
}

#[test]
fn production_source_has_no_range() {
    assert!(line_ranges(&file("src/main/java/NamingFixtureTest.java", FIXTURE)).is_empty());
}

#[test]
fn test_fixture_names_are_not_reported() {
    let found = naming_findings("src/test/java/NamingFixtureTest.java", FIXTURE);
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn production_dto_names_are_still_reported() {
    let found = naming_findings("src/main/java/NamingFixtureTest.java", FIXTURE);
    assert!(found.iter().any(|f| f.rule == "ParameterName" && f.line == 6), "{found:?}");
    assert!(found.iter().any(|f| f.rule.contains("GoogleNonConstantFieldNameCheck")), "{found:?}");
    assert!(found.iter().any(|f| f.rule.contains("AbbreviationAsWordInNameCheck")), "{found:?}");
}
