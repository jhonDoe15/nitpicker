//! Runs the engine on a fixture of PMD's Java rules and reads the rows PMD gave for it. `fixtures/pmd-<name>/` holds the
//! Java files, `rules/<name>/` the rule lists and `expected/<name>/` the rows.
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

pub type Row = (String, String, u64, u64, String);

pub fn tests() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests")
}

pub fn read<T: serde::de::DeserializeOwned>(path: &Path) -> T {
    serde_json::from_str(&std::fs::read_to_string(path).expect("a file")).expect("json")
}

/// A fixture, by the name it has in the folders of the tests.
pub struct Fixture(pub &'static str);

impl Fixture {
    fn folder(&self) -> PathBuf {
        tests().join(format!("fixtures/pmd-{}", self.0))
    }

    pub fn report(&self, rules: &Path, name: &str) -> Value {
        let out = std::env::temp_dir().join(format!("nitpicker-{}-{}-{name}.json", self.0, std::process::id()));
        let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
            .arg(self.folder())
            .args(["--rules", "_XPath", "--out"])
            .arg(&out)
            .arg("--xpath-rules")
            .arg(rules)
            .status()
            .expect("engine runs");
        assert!(status.success());
        let report = read(&out);
        let _ = std::fs::remove_file(&out);
        report
    }

    pub fn rows(&self, report: &Value) -> Vec<Row> {
        let root = format!("{}/", self.folder().display());
        let text = |value: &Value| value.as_str().expect("text").to_string();
        let row = |found: &Value| {
            (
                text(&found["file"]).replacen(&root, "", 1),
                text(&found["rule"]),
                found["line"].as_u64().expect("line"),
                found["column"].as_u64().expect("column"),
                text(&found["message"]),
            )
        };
        let mut rows: Vec<Row> = report["findings"]
            .as_array()
            .expect("findings")
            .iter()
            .map(row)
            .collect();
        rows.sort();
        rows
    }

    pub fn expected(&self, name: &str) -> Vec<Row> {
        read(&tests().join(format!("expected/{}/{name}.json", self.0)))
    }

    pub fn found(&self, name: &str) -> Vec<Row> {
        let rules = tests().join(format!("rules/{}/{name}.json", self.0));
        self.rows(&self.report(&rules, name))
    }
}
