//! Runs PMD XPath rules, read from a rule list, on the PMD-shaped tree of each file.
mod compiled;
mod prepared;
mod running;
mod scope;

use super::tree::PmdTree;
use super::xpath::eval::Machine;
use super::xpath::vouched::Facts;
use crate::engine::request::cache::Kept;
use crate::engine::settings::debug_value;
use crate::engine::source::{ParentTable, SourceFile};
use crate::engine::{FileRule, Project, finding::Finding};
use crate::java::types::project::JavaProject;
use crate::java::types::scope::{FileScope, Resolver};
use compiled::Compiled;
use prepared::{Lent, Prepared};
use running::Ran;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Mutex;

#[derive(serde::Deserialize, Clone)]
pub struct Written {
    pub name: String,
    #[serde(default)]
    pub xpath: String,
    /// The PMD class of a rule written in Java, run by its port in `super::coded` in place of a query.
    #[serde(default)]
    pub port: String,
    #[serde(default)]
    pub message: String,
    /// PMD's `violationSuppressXPath`: a finding is dropped when this query, run on its node, selects a node.
    #[serde(default)]
    pub suppress: String,
    /// Rule properties other than the query; the query reads them as variables.
    #[serde(default)]
    pub properties: BTreeMap<String, Property>,
    /// PMD's `include-pattern` and `exclude-pattern` of the ruleset the rule runs in: each must match a whole
    /// path. A file a pattern of `exclude` matches is skipped unless a pattern of `include` matches it too.
    #[serde(default)]
    pub include: Vec<String>,
    #[serde(default)]
    pub exclude: Vec<String>,
    /// Answer only while the rule stays inside the vouched set (`xpath/vouched.rs`); on anything else, hand it back
    /// to PMD with a `_HandBack` row per file. Rules of a project's own ruleset are sent this way.
    #[serde(default)]
    pub vouch: bool,
}

#[derive(serde::Deserialize, Clone)]
pub struct Property {
    #[serde(rename = "type", default)]
    pub kind: String,
    pub value: String,
}

pub struct XPathRules {
    prepared: std::sync::Arc<Prepared>,
    /// With `--debug xpath-vouched-out`: where to write what the rules used, and what they have used so far.
    recording: Option<(String, Mutex<Facts>)>,
    /// What each rule came to on all files; its trouble is the first it met.
    totals: Mutex<BTreeMap<String, Ran>>,
    /// Whether `--rules` named `_XPath`; the request's custom Java rules (`custom`) run on the same tree either way.
    named: std::sync::OnceLock<bool>,
    custom: Option<std::sync::Arc<crate::custom::java::Active>>,
    /// The comment that suppresses the findings on its line.
    marker: String,
}

thread_local! {
    static COPIES: RefCell<Kept<Option<Rc<Lent>>>> = const { RefCell::new(Kept::new()) };
}

/// The rules of the request's `--xpath-rules` file, none without one.
fn written(request: &crate::engine::request::Request) -> Option<(&str, std::sync::Arc<Vec<Written>>)> {
    let path = request.text("--xpath-rules")?;
    Some((
        path,
        super::rule_file::read(path).unwrap_or_else(|problem| refuse(&problem)),
    ))
}

/// The name and message of each rule of the request's `--xpath-rules` file.
pub fn listed(request: &crate::engine::request::Request) -> Vec<(String, String)> {
    written(request).map_or_default(|(_, written)| {
        written
            .iter()
            .map(|rule| (rule.name.clone(), rule.message.clone()))
            .collect()
    })
}

impl XPathRules {
    /// The rules of `--xpath-rules` (a JSON list of name, xpath and message), narrowed by `--xpath-only` and the
    /// rule names `--rules` gives.
    pub fn from_env(request: &crate::engine::request::Request) -> Option<XPathRules> {
        let (path, parsed) = written(request)?;
        let only = crate::java::selection::of(request, "_XPath");
        if let Some(unknown) = only
            .iter()
            .flatten()
            .find(|name| !parsed.iter().any(|rule| rule.name == **name))
        {
            refuse(&format!("--xpath-only names {unknown}, which {path} does not list"));
        }
        let prepared = prepared::of(&parsed, only);
        let recording =
            debug_value("xpath-vouched-out").map(|path| (path.to_string(), Mutex::new(prepared.used.clone())));
        Some(XPathRules::made(prepared, recording, request))
    }

    /// No XPath rules: the tree is built for the custom Java rules alone.
    pub fn none(request: &crate::engine::request::Request) -> XPathRules {
        XPathRules::made(Prepared::none(), None, request)
    }

    fn made(
        prepared: std::sync::Arc<Prepared>,
        recording: Option<(String, Mutex<Facts>)>,
        request: &crate::engine::request::Request,
    ) -> XPathRules {
        let (totals, custom) = (Mutex::new(BTreeMap::new()), request.custom_java.clone());
        XPathRules {
            prepared,
            recording,
            totals,
            named: Default::default(),
            custom,
            marker: super::suppress::marker_of(request),
        }
    }

    /// This thread's copy of the compiled rules.
    fn copies(&self) -> Rc<Lent> {
        COPIES.with(|slot| {
            let mut kept = crate::engine::request::cache::for_request(slot, self.prepared.id);
            kept.get_or_insert_with(|| Rc::new(self.prepared.lend())).clone()
        })
    }
}

impl Drop for XPathRules {
    fn drop(&mut self) {
        if let Some((path, facts)) = &self.recording {
            let _ = std::fs::write(path, facts.lock().map_or_default(|facts| facts.text()));
        }
        let Some(path) = debug_value("xpath-stats") else {
            return;
        };
        eprintln!(
            "types and calls for rules: {} ms (all threads)",
            super::xpath::library::TYPE_NANOS.load(std::sync::atomic::Ordering::Relaxed) / 1_000_000
        );
        let totals = self.totals.lock().map_or_default(|totals| totals.clone());
        let rows: Vec<serde_json::Value> = totals
            .iter()
            .map(|(name, ran)| {
                let ms = ran.nanos as f64 / 1e6;
                serde_json::json!({
                    "rule": name, "files": ran.files, "ms": ms, "findings": ran.findings, "trouble": ran.trouble,
                })
            })
            .collect();
        let _ = std::fs::write(path, serde_json::to_string_pretty(&rows).unwrap_or_default());
    }
}

impl FileRule for XPathRules {
    fn id(&self) -> &'static str {
        "_XPath"
    }
    fn needs_project(&self) -> bool {
        true
    }
    fn selected(&self, only: Option<&[String]>) -> bool {
        let named = *self
            .named
            .get_or_init(|| only.is_some_and(|ids| ids.iter().any(|id| id == self.id())));
        named || crate::custom::java::active(self.custom.as_deref())
    }
    fn check(&self, _file: &SourceFile, _out: &mut Vec<Finding>) {}
    fn check_in(&self, file: &SourceFile, project: &Project, out: &mut Vec<Finding>) {
        let Some(project) = project.downcast_ref::<JavaProject>() else {
            return;
        };
        let _parents = ParentTable::of(file.tree.root_node());
        let scope = &FileScope::of(file);
        let resolver = Resolver::new(&project.index, file, scope);
        let tree = PmdTree::build(file, file.tree.root_node(), &resolver);
        if tree.nodes.is_empty() {
            return;
        }
        let machine = Machine::new(&tree, file, &resolver);
        let rules = self.copies();
        crate::custom::java::run(self.custom.as_deref(), &machine, out);
        let is_named = self.named.get().copied().unwrap_or(false);
        let ran = if is_named {
            running::run(self, &rules, &machine, out)
        } else {
            Vec::new()
        };
        warn_when_slow(&file.path, &rules, &ran);
        if let Ok(mut totals) = self.totals.lock() {
            for (rule, ran) in rules.iter().zip(ran) {
                totals.entry(rule.name.clone()).or_default().add(ran, &file.path);
            }
        }
    }
}

/// With `--debug slow-xpath`: names a file on which the rules took longer than the limit, and the slowest rule.
fn warn_when_slow(path: &str, rules: &[Compiled], ran: &[Ran]) {
    let limit = debug_value("slow-xpath").and_then(|limit| limit.parse::<u128>().ok());
    let spent: u128 = ran.iter().map(|ran| ran.nanos / 1_000_000).sum();
    if limit.is_some_and(|limit| spent > limit) {
        let worst = rules.iter().zip(ran).max_by_key(|(_, ran)| ran.nanos);
        let worst = worst.map_or_default(|(rule, _)| rule.name.as_str());
        eprintln!("slow: {spent} ms {path} (most in {worst})");
    }
}

/// The shared concept that answers a rule of nitpicker's own in place of its query. A vouched rule, one of the
/// project's own rulesets or one the project overrides, keeps its query: only a query can be vouched for.
fn shared_concept(rule: &Written) -> Option<super::coded::Port> {
    let named = rule
        .properties
        .get(crate::java::context::concepts::PROPERTY)
        .filter(|_| !rule.vouch)?;
    crate::java::context::concepts::port(&named.value)
        .or_else(|| refuse(&format!("rule {} names the unknown concept {}", rule.name, named.value)))
}

fn refuse(problem: &str) -> ! {
    crate::engine::stop::stop(2, &format!("nitpicker-engine: {problem}"))
}
