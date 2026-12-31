//! The project's resolved policy, the JSON file nitpicker writes once for a run: what the layout needs as typed
//! values, everything else as JSON.
use serde::Deserialize;
use serde_json::Value;
use std::path::Path;

#[derive(Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LayoutOptions {
    pub source_roots: Option<Vec<String>>,
    pub test_roots: Option<Vec<String>>,
    pub excluded_globs: Option<Vec<String>>,
    pub entry_points: Option<Vec<String>>,
    pub colocated_tests: Value,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TestFiles {
    pub include: Vec<String>,
    pub exclude: Vec<String>,
    pub include_regexes: Vec<String>,
    pub exclude_regexes: Vec<String>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Tests {
    test_files: Option<TestFiles>,
    runner: Option<String>,
    detected_runner: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Tools {
    tests: Option<Tests>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Frameworks {
    entry_points: Option<Vec<String>>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Known {
    layout: Option<LayoutOptions>,
    exclude: Option<Vec<String>>,
    generated_files: Option<Vec<String>>,
    frameworks: Option<Frameworks>,
    tools: Option<Tools>,
}

#[derive(Default)]
pub struct Policy {
    json: Value,
    known: Known,
}

impl Policy {
    pub fn read(file: &Path) -> Result<Policy, String> {
        let shown = file.display();
        let text =
            std::fs::read_to_string(file).map_err(|problem| format!("cannot read the policy {shown}: {problem}"))?;
        Policy::parse(&text).map_err(|problem| format!("the policy {shown} {problem}"))
    }

    pub fn parse(text: &str) -> Result<Policy, String> {
        let json: Value = serde_json::from_str(text).map_err(|problem| format!("is not valid JSON: {problem}"))?;
        if !json.is_object() {
            return Err("must contain a JSON object".to_string());
        }
        let known = Known::deserialize(&json).map_err(|problem| format!("has an unexpected value: {problem}"))?;
        Ok(Policy { json, known })
    }

    /// The value at the end of these keys, `null` when there is none: `policy.at(&["tools", "typescript"])`.
    pub fn at(&self, keys: &[&str]) -> &Value {
        keys.iter().fold(&self.json, |value, key| &value[*key])
    }

    pub fn is_javascript(&self) -> bool {
        self.json["preset"] == "javascript"
    }

    pub fn layout(&self) -> LayoutOptions {
        self.known.layout.clone().unwrap_or_default()
    }

    pub fn exclude(&self) -> &[String] {
        self.known.exclude.as_deref().unwrap_or_default()
    }

    pub fn generated_files(&self) -> &[String] {
        self.known.generated_files.as_deref().unwrap_or_default()
    }

    /// Whether the project keeps metrics: `"metrics": false` turns them off.
    pub fn records_metrics(&self) -> bool {
        self.json["metrics"] != false
    }

    /// The files outside the layout's own that frameworks load, after those the project names.
    pub fn entry_points(&self) -> Vec<String> {
        let named = self
            .known
            .layout
            .iter()
            .filter_map(|layout| layout.entry_points.as_ref());
        let loaded = self
            .known
            .frameworks
            .iter()
            .filter_map(|frameworks| frameworks.entry_points.as_ref());
        named.chain(loaded).flatten().cloned().collect()
    }

    /// The patterns the project's test runner was found to collect, else the defaults of the runner it uses.
    pub fn test_files(&self) -> TestFiles {
        let tests = self.known.tools.as_ref().and_then(|tools| tools.tests.as_ref());
        let runner = tests.and_then(|tests| tests.runner.as_deref().or(tests.detected_runner.as_deref()));
        tests
            .and_then(|tests| tests.test_files.clone())
            .unwrap_or_else(|| super::layout::test_files::defaults_of(runner))
    }
}
