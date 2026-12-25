//! knip's `IssueCollector` for the dependency issues: the first issue of a name in a file is kept, files matching
//! `ignore` have none, and what `ignoreDependencies`, `ignoreBinaries` and `ignoreUnresolved` name is taken out at the
//! end (`removeIgnoredIssues`).
use super::deputy::is_global_binary;
use super::manifest::Manifest;
use crate::typescript::js_regex::JsRegex;
use crate::typescript::knip::files::paths;
use crate::typescript::knip::follow::handle::{OBJECT_KEYS, package_name};
use crate::typescript::knip::picomatch::Set as GlobSet;
use crate::typescript::knip::unused_files::{Hand, hand, ignore_matchers, is_ignored, listed};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashSet};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(super) enum Kind {
    Binaries,
    Dependencies,
    DevDependencies,
    OptionalPeerDependencies,
    Unlisted,
    Unresolved,
}

const KINDS: [Kind; 6] = [
    Kind::Binaries,
    Kind::Dependencies,
    Kind::DevDependencies,
    Kind::OptionalPeerDependencies,
    Kind::Unlisted,
    Kind::Unresolved,
];

/// `IGNORED_DEPENDENCIES` of `constants.ts`.
const ALWAYS_IGNORED: [&str; 2] = ["knip", "typescript"];

impl Kind {
    pub(super) fn name(self) -> &'static str {
        match self {
            Kind::Binaries => "binaries",
            Kind::Dependencies => "dependencies",
            Kind::DevDependencies => "devDependencies",
            Kind::OptionalPeerDependencies => "optionalPeerDependencies",
            Kind::Unlisted => "unlisted",
            Kind::Unresolved => "unresolved",
        }
    }

    /// `getIncludedIssueTypes`: without `dependencies`, knip leaves out the other two manifest lists too.
    fn is_off(self, rules: &Value) -> bool {
        let in_manifest = matches!(self, Kind::DevDependencies | Kind::OptionalPeerDependencies);
        rules[self.name()] == "off" || (in_manifest && rules["dependencies"] == "off")
    }
}

/// `pos` in UTF-16 code units from 0, `line` and `col` from 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Place {
    pub pos: usize,
    pub line: usize,
    pub col: usize,
}

#[derive(Debug)]
pub(super) struct Issue {
    pub kind: Kind,
    pub file: String,
    pub name: String,
    pub place: Option<Place>,
}

impl Issue {
    pub(super) fn at(kind: Kind, file: &str, name: &str, place: Place) -> Issue {
        Issue {
            kind,
            file: file.to_string(),
            name: name.to_string(),
            place: Some(place),
        }
    }

    pub(super) fn of_input(kind: Kind, file: &str, name: &str) -> Issue {
        Issue {
            kind,
            file: file.to_string(),
            name: name.to_string(),
            place: None,
        }
    }

    fn to_json(&self) -> Value {
        match self.place {
            Some(place) if self.kind != Kind::Binaries => {
                json!({ "name": self.name, "line": place.line, "col": place.col, "pos": place.pos })
            }
            _ => json!({ "name": self.name }),
        }
    }
}

/// An entry of an ignore list (`toRegexOrString`).
enum Ignored {
    Text(String),
    Pattern(JsRegex),
}

impl Ignored {
    fn new(text: &str) -> Result<Ignored, Hand> {
        if !text.contains(['*', '+', '\\', '(', '|', '{', '^', '$']) {
            return Ok(Ignored::Text(text.to_string()));
        }
        JsRegex::new(text, "")
            .map(Ignored::Pattern)
            .ok_or_else(|| vec![format!("ignore pattern {text}")])
    }

    fn matches(&self, name: &str) -> Result<bool, Hand> {
        match self {
            Ignored::Text(text) => Ok(text == name),
            Ignored::Pattern(pattern) => {
                let units: Vec<u16> = name.encode_utf16().collect();
                pattern
                    .test(&units)
                    .ok_or_else(|| vec!["ignore pattern that runs too long".to_string()])
            }
        }
    }
}

pub(super) struct Issues {
    cwd: String,
    hidden: Vec<GlobSet>,
    off: Vec<Kind>,
    dependencies: Vec<Ignored>,
    binaries: Vec<Ignored>,
    unresolved: Vec<Ignored>,
    seen: HashSet<(Kind, String, String)>,
    issues: Vec<Issue>,
}

impl Issues {
    pub(super) fn new(cwd: &str, config: &Value) -> Result<Issues, Hand> {
        let read = |key: &str, production: bool| -> Result<Vec<Ignored>, Hand> {
            let is_list = |value: &Value| value.as_array().is_some_and(|items| items.iter().all(Value::is_string));
            if config.get(key).is_some_and(|value| !is_list(value)) {
                return hand(format!("config {key} that is no list of texts"));
            }
            let entries = listed(config, key, Vec::new());
            entries
                .iter()
                .filter(|entry| !(production && entry.ends_with('!')))
                .map(|entry| Ignored::new(entry))
                .collect()
        };
        Ok(Issues {
            cwd: cwd.to_string(),
            hidden: ignore_matchers(cwd, config, &["ignore"])?,
            off: KINDS.into_iter().filter(|kind| kind.is_off(&config["rules"])).collect(),
            dependencies: read("ignoreDependencies", true)?,
            binaries: read("ignoreBinaries", true)?,
            unresolved: read("ignoreUnresolved", false)?,
            seen: HashSet::new(),
            issues: Vec::new(),
        })
    }

    pub(super) fn add(&mut self, issue: Issue) -> Result<(), Hand> {
        if self.off.contains(&issue.kind) || is_ignored(&self.hidden, &issue.file)? {
            return Ok(());
        }
        if OBJECT_KEYS.contains(&issue.name.as_str()) {
            return hand(format!(
                "a dependency named {}, which every JavaScript object has",
                issue.name
            ));
        }
        if self.seen.insert((issue.kind, issue.file.clone(), issue.name.clone())) {
            self.issues.push(issue);
        }
        Ok(())
    }

    /// `removeIgnoredIssues`.
    fn is_removed(&self, issue: &Issue, manifest: &Manifest) -> Result<bool, Hand> {
        let any = |list: &[Ignored], name: &str| -> Result<bool, Hand> {
            for entry in list {
                if entry.matches(name)? {
                    return Ok(true);
                }
            }
            Ok(false)
        };
        if issue.kind == Kind::Binaries {
            return Ok(is_global_binary(&issue.name) || any(&self.binaries, &issue.name)?);
        }
        if let Some(package) = package_name(&issue.name) {
            let repeated = issue.kind == Kind::DevDependencies && manifest.has("dependencies", package);
            let removed = match ALWAYS_IGNORED.contains(&package) {
                true => !repeated,
                false => any(&self.dependencies, package)?,
            };
            if removed {
                return Ok(true);
            }
        }
        Ok(issue.kind == Kind::Unresolved && any(&self.unresolved, &issue.name)?)
    }

    /// The rows of knip's JSON reporter, by file and then place; knip's own order follows its walk.
    pub(super) fn report(self, manifest: &Manifest) -> Result<Vec<Value>, Hand> {
        let mut rows: BTreeMap<&str, BTreeMap<Kind, Vec<&Issue>>> = BTreeMap::new();
        for issue in &self.issues {
            if !self.is_removed(issue, manifest)? {
                rows.entry(&issue.file)
                    .or_default()
                    .entry(issue.kind)
                    .or_default()
                    .push(issue);
            }
        }
        let row = |(file, mut kinds): (&str, BTreeMap<Kind, Vec<&Issue>>)| {
            let mut row = json!({ "file": paths::relative(&self.cwd, file) });
            for kind in KINDS {
                let mut found = kinds.remove(&kind).unwrap_or_default();
                found.sort_by_key(|issue| (issue.place.map(|place| place.pos), &issue.name));
                row[kind.name()] = found.into_iter().map(Issue::to_json).collect();
            }
            row
        };
        Ok(rows.into_iter().map(row).collect())
    }
}

/// Hands back when knip's answer for `value` is not known.
pub(super) fn known<T>(value: Option<T>, reason: &str) -> Result<T, Hand> {
    value.map_or_else(|| hand(reason), Ok)
}
