//! `SpringContextPerMockSet`: test classes that share a configuration but not their mock beans, so each set of mocks
//! starts a Spring context of its own.
mod classes;
mod contexts;
#[cfg(test)]
mod tests;

use super::{Row, row};
use classes::{TestClass, test_class};
use contexts::{Extra, extra_contexts};
use rayon::prelude::*;
use regex::Regex;
use rustc_hash::FxHashSet;
use serde_json::json;
use std::sync::LazyLock;

/// A test file of a module of the build.
pub struct Test<'a> {
    pub display: &'a str,
    pub text: &'a str,
    pub module: usize,
}

static BOOT_TEST: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"@SpringBootTest(?-u:\b)").expect("pattern"));
static WORTH_READING: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?-u:@SpringBootTest\b|\bextends\b|\babstract\b)").expect("pattern"));
static EXTENDED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?-u:\b)extends[\s\u{FEFF}]+(?:[0-9A-Za-z_]+\.)*([0-9A-Za-z_]+)").expect("pattern"));
static LOCAL_CONFIGURATION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?-u:@SpringBoot(?:Application|Configuration)\b)").expect("pattern"));

/// Whether a row holds for any module, or only for one with several applications or without.
#[derive(Clone, Copy)]
enum Applications {
    Any,
    One,
    Several,
}

impl Applications {
    fn name(self) -> &'static str {
        match self {
            Applications::Any => "any",
            Applications::One => "one",
            Applications::Several => "several",
        }
    }
}

fn shown(extra: &Extra, module: usize, applications: Applications) -> Row {
    let data = json!({
        "name": extra.reported.name,
        "contexts": extra.contexts,
        "sharing": extra.sharing,
        "alike": extra.alike,
        "example": extra.example.name,
        "mocks": extra.mocks,
        "module": module,
        "applications": applications.name(),
    });
    row(extra.reported.file, extra.reported.line, data)
}

fn base_name(display: &str) -> &str {
    let name = display.rsplit('/').next().unwrap_or(display);
    name.strip_suffix(".java").unwrap_or(name)
}

fn module_rows(tests: &[Test]) -> Vec<Row> {
    if !tests.par_iter().any(|test| BOOT_TEST.is_match(test.text)) {
        return Vec::new();
    }
    let parents: FxHashSet<&str> = tests
        .par_iter()
        .flat_map_iter(|test| EXTENDED.captures_iter(test.text))
        .filter_map(|found| found.get(1).map(|name| name.as_str()))
        .collect();
    let classes: Vec<TestClass> = tests
        .par_iter()
        .filter(|test| WORTH_READING.is_match(test.text) || parents.contains(base_name(test.display)))
        .filter_map(|test| test_class(test.display, test.text))
        .collect();
    let module = tests[0].module;
    let rows = |by_package: bool, applications: Applications| -> Vec<Row> {
        let extras = extra_contexts(&classes, by_package);
        extras.iter().map(|extra| shown(extra, module, applications)).collect()
    };
    if tests.iter().any(|test| LOCAL_CONFIGURATION.is_match(test.text)) {
        return rows(true, Applications::Any);
    }
    let mut found = rows(false, Applications::One);
    if !found.is_empty() {
        found.extend(rows(true, Applications::Several));
    }
    found
}

/// The rows of each module; the tests of one follow each other. A module with rows for `one` application also has
/// those for `several`, and the TypeScript side keeps the ones that fit the module.
pub fn rows(tests: &[Test]) -> Vec<Row> {
    tests
        .chunk_by(|left, right| left.module == right.module)
        .flat_map(module_rows)
        .collect()
}
