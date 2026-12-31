//! The settings of one request: what differs between the source sets of a build (the narrowing of a group, the
//! roots a check reads or skips, the custom rules). They travel in `Options`, so one process can answer several
//! requests, each with its own values. Settings that are the same for the whole build stay in `settings`.
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::Arc;

pub mod cache;

/// The flags a request carries; `settings` refuses to answer for them.
pub const PER_REQUEST: &[&str] = &[
    "--errorprone-only",
    "--errorprone-may-report",
    "--errorprone-context-roots",
    "--errorprone-audit-classes",
    "--spotbugs-only",
    "--spotbugs-context-roots",
    "--spotbugs-audit-classes",
    "--xpath-only",
    "--main-roots",
    "--main-classpath",
    "--checkreturnvalue-packages",
    "--nullaway-packages",
    "--errorprone-quiet-generated",
    "--checkstyle-modules",
    "--xpath-rules",
    "--suppress-marker",
    "--synthetic-parameter-names",
];

#[derive(Default, Clone)]
pub struct Request {
    given: HashMap<&'static str, Vec<String>>,
    /// The members of each group that `--rules` named, by group (`_ErrorProne`, `_SpotBugs`, `_XPath`).
    pub named: BTreeMap<&'static str, Vec<String>>,
    /// The custom Java rules of the request.
    pub custom_java: Option<Arc<crate::custom::java::Active>>,
    /// What the requests that share this know about their class path entries.
    pub looked: Arc<crate::java::types::index::entries::Looked>,
}

fn flag_of(flag: &str) -> &'static str {
    PER_REQUEST
        .iter()
        .find(|known| **known == flag)
        .copied()
        .unwrap_or_else(|| panic!("{flag} is no setting of a request"))
}

impl Request {
    /// The values of the command line and its `--run` files.
    pub fn from_settings() -> Request {
        let given = PER_REQUEST
            .iter()
            .filter_map(|flag| super::settings::given(flag).map(|values| (*flag, values.clone())))
            .collect();
        Request {
            given,
            ..Request::default()
        }
    }

    /// The request with one more value of a flag, as if the command line gave it once more.
    pub fn with(mut self, flag: &str, value: &str) -> Request {
        self.given.entry(flag_of(flag)).or_default().push(value.to_string());
        self
    }

    /// Whether a switch was given.
    pub fn on(&self, flag: &str) -> bool {
        self.given.contains_key(flag_of(flag))
    }

    /// The value given last.
    pub fn text(&self, flag: &str) -> Option<&str> {
        self.given
            .get(flag_of(flag))
            .and_then(|values| values.last())
            .map(String::as_str)
    }

    /// The comma-separated names, every time the flag was given.
    pub fn names(&self, flag: &str) -> Option<Vec<String>> {
        super::settings::split_names(self.given.get(flag_of(flag))?)
    }

    /// The paths, split like a class path, every time the flag was given.
    pub fn paths(&self, flag: &str) -> Vec<PathBuf> {
        self.given
            .get(flag_of(flag))
            .map_or_default(|values| super::settings::split_paths(values))
    }
}

#[cfg(test)]
mod tests;
