//! What the settings files and the test itself say about a key, as every value it may have.
pub mod files;

use files::{Files, squashed};
use regex::Regex;
use std::sync::{Arc, LazyLock};

static PLACEHOLDER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\$\{\s*([A-Za-z0-9_.\-]+)\s*(?::([^{}]*))?\}$").expect("pattern"));
static ADDED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"\badd\(\s*"([A-Za-z0-9_.\-]+)"\s*,\s*\(\s*\)\s*->\s*"([^"]*)"\s*\)"#).expect("pattern")
});
static LITERAL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?s)"""(.*?)"""|"((?:[^"\\\n]|\\.)*)""#).expect("pattern"));

/// The key of a `key=value` line.
static NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\w[\w.\-\[\]]*\s*$").expect("pattern"));

const MAX_NESTING: usize = 3;

#[derive(Default)]
pub struct Settings {
    files: Arc<Files>,
    /// The `registry.add("key", () -> "value")` calls of the test.
    added: Vec<(String, String)>,
    /// Every line of the string literals in the test and in the test sources it names.
    lines: Vec<String>,
}

impl Settings {
    pub fn new(files: Arc<Files>, test: &str) -> Settings {
        let added = ADDED
            .captures_iter(test)
            .map(|pair| (squashed(&pair[1]), pair[2].to_string()))
            .collect();
        let rest = ADDED.replace_all(test, "");
        let mut lines = Vec::new();
        for literal in LITERAL.captures_iter(&rest) {
            let text = literal.get(1).or(literal.get(2)).map_or("", |text| text.as_str());
            let written = text.lines().flat_map(|line| line.split("\\n"));
            lines.extend(written.map(|line| line.trim().trim_start_matches("--").to_string()));
        }
        Settings { files, added, lines }
    }

    /// The values the test itself gives a key; `None` when it names the key and the value is not clear.
    fn own_values(&self, key: &str) -> Option<Vec<String>> {
        let mut found: Vec<String> = self
            .added
            .iter()
            .filter(|(name, _)| name == key)
            .map(|(_, value)| value.clone())
            .collect();
        for line in &self.lines {
            let pair = line.split_once(['=', ':']).filter(|(name, _)| NAME.is_match(name));
            match pair.map(|(name, value)| (squashed(name.trim()) == key, value.trim())) {
                Some((true, "")) => return None,
                Some((true, value)) => found.push(value.to_string()),
                Some((false, value)) if !squashed(value).contains(key) => {}
                _ if squashed(line).contains(key) => return None,
                _ => {}
            }
        }
        Some(found)
    }

    /// Every value a key may have in the test; `None` when one of them is not known.
    pub fn values(&self, key: &str, default: Option<&str>) -> Option<Vec<String>> {
        self.nested_values(key, default, 0)
    }

    fn nested_values(&self, key: &str, default: Option<&str>, nesting: usize) -> Option<Vec<String>> {
        let key = squashed(key);
        if self.files.unclear || nesting > MAX_NESTING || self.files.others.iter().any(|text| text.contains(&key)) {
            return None;
        }
        let written = self.files.values.get(&key);
        let mut found = Vec::new();
        for value in written.into_iter().flatten().chain(&self.own_values(&key)?) {
            match PLACEHOLDER.captures(value) {
                Some(outer) => {
                    let inner = outer.get(2).map(|inner| inner.as_str());
                    found.extend(self.nested_values(&outer[1], inner, nesting + 1)?);
                }
                None if value.contains("${") => return None,
                None => found.push(value.clone()),
            }
        }
        if written.is_none() || self.files.hidden {
            found.extend(default.map(str::to_string));
        }
        (!found.is_empty()).then_some(found)
    }

    /// Every value of a text that is written out or a placeholder: `"${jobs.delay:5000}"`.
    pub fn resolve(&self, text: &str) -> Option<Vec<String>> {
        match PLACEHOLDER.captures(text) {
            Some(parts) => self.values(&parts[1], parts.get(2).map(|default| default.as_str())),
            None if text.contains("${") || text.contains("#{") => None,
            None => Some(vec![text.to_string()]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Arc, Files, Settings};

    fn settings(yaml: &str, test: &str) -> Settings {
        let mut files = Files::default();
        files.read(yaml, false);
        Settings::new(Arc::new(files), test)
    }

    #[test]
    fn a_key_has_every_value_that_a_file_or_the_test_gives_it() {
        let yaml = "jobs:\n  # how often\n  delay-ms: ${DELAY:5000} # ms\n  on: \"true\"\nother: {deep: 1}\n";
        let of = |test: &str, text: &str| settings(yaml, test).resolve(text);
        let known = |values: &[&str]| Some(values.iter().map(|value| value.to_string()).collect::<Vec<_>>());
        assert_eq!(
            of("(properties = \"jobs.delayMs=9\")", "${jobs.delay-ms:7}"),
            known(&["5000", "9"])
        );
        assert_eq!(of("add(\"jobs.on\", () -> own())", "${jobs.on}"), None);
        assert_eq!(
            of("add(\"jobs.on\", () -> \"false\")", "${jobs.on}"),
            known(&["true", "false"])
        );
        assert_eq!(
            of("(args = \"--jobs.on=false\")", "${jobs.on}"),
            known(&["true", "false"])
        );
        assert_eq!(
            of("(properties = \"\"\"\n  a=1\n  jobs.on=false\n\"\"\")", "${jobs.on}"),
            known(&["true", "false"])
        );
        assert_eq!(of("(properties = \"jobs.on=\" + ON)", "${jobs.on}"), None);
        assert_eq!(of("", "${jobs.on}"), known(&["true"]));
        assert_eq!(of("", "${other.deep}"), known(&["1"]));
        assert_eq!(of("", "${jobs.gone:3}"), known(&["3"]));
        assert_eq!(of("", "${jobs.gone}"), None);
        assert_eq!(of("", "#{bean.delay}"), None);
    }

    #[test]
    fn a_file_that_cannot_be_read_or_another_place_that_names_the_key_leaves_it_unknown() {
        assert_eq!(settings("jobs: [\n", "").resolve("${jobs.on:1}"), None);
        let others = vec![super::squashed("<systemPropertyVariables><jobs.on>false</jobs.on>")];
        let files = Files {
            others,
            ..Files::default()
        };
        assert_eq!(Settings::new(Arc::new(files), "").resolve("${jobs.on:1}"), None);
    }

    #[test]
    fn properties_are_read_with_every_separator() {
        let mut files = Files::default();
        files.read("a.b = 1\n# c=2\nd:3\ne 4\n", true);
        let values = |key: &str| files.values.get(key).cloned();
        assert_eq!(values("ab"), Some(vec!["1".to_string()]));
        assert_eq!((values("c"), values("d")), (None, Some(vec!["3".to_string()])));
        assert_eq!(values("e"), Some(vec!["4".to_string()]));
    }
}
