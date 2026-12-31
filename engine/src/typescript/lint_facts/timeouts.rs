//! How long a test and a hook of the file may declare to take. The caller resolves the limits of the policy; which of
//! them a file has depends on its path.
use super::{Asked, Fact};
use crate::project::glob::Globs;
use regex::Regex;
use serde::{Deserialize, Deserializer};
use std::sync::LazyLock;

static INTEGRATION_NAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\.(?:e2e|integration)\.[^/]+$").expect("pattern"));

#[derive(Clone, Copy, Deserialize)]
struct Limits {
    test: u64,
    hook: u64,
}

/// The limits of a unit test and those of an integration test.
#[derive(Deserialize)]
struct Tiers {
    unit: Limits,
    integration: Limits,
}

fn globs<'de, D: Deserializer<'de>>(from: D) -> Result<Globs, D::Error> {
    Globs::new(&Vec::<String>::deserialize(from)?).map_err(serde::de::Error::custom)
}

/// A part of the tests with limits of its own.
#[derive(Deserialize)]
struct Part {
    name: String,
    #[serde(deserialize_with = "globs")]
    include: Globs,
    tiers: Tiers,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Timeouts {
    tiers: Tiers,
    parts: Vec<Part>,
}

impl Timeouts {
    fn of(&self, file: &str) -> Result<&Tiers, String> {
        let parts: Vec<&Part> = self.parts.iter().filter(|part| part.include.is_match(file)).collect();
        match parts.as_slice() {
            [] => Ok(&self.tiers),
            [part] => Ok(&part.tiers),
            several => {
                let names: Vec<&str> = several.iter().map(|part| part.name.as_str()).collect();
                Err(format!(
                    "test file \"{file}\" belongs to multiple timeout projects: {}",
                    names.join(", ")
                ))
            }
        }
    }
}

fn is_integration_test(asked: &Asked, file: &str) -> bool {
    let folders = file.rsplit_once('/').map_or("", |(folders, _)| folders);
    let is_folder = |name: &str| matches!(name, "e2e" | "integration") || (name.ends_with("-e2e") && name.len() > 4);
    asked.project.layout.is_end_to_end_test(file)
        || INTEGRATION_NAME.is_match(file)
        || folders.split('/').any(is_folder)
}

pub fn ceilings(asked: &Asked) -> Result<Vec<Fact>, String> {
    let file = asked.project.below_root(asked.file);
    let tiers = asked.project.timeouts.of(&file)?;
    let limits = if is_integration_test(asked, &file) {
        tiers.integration
    } else {
        tiers.unit
    };
    Ok(vec![
        ("test-ceiling", limits.test.to_string()),
        ("hook-ceiling", limits.hook.to_string()),
    ])
}

pub fn of_a_test(asked: &Asked) -> Result<Vec<Fact>, String> {
    let file = asked.project.below_root(asked.file);
    let tiers = asked.project.timeouts.of(&file)?;
    Ok(vec![("timeout", tiers.unit.test.to_string())])
}
