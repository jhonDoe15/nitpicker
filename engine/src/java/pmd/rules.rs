//! Runs PMD XPath rules, read from a rule list, on the PMD-shaped tree of each file.
use super::tree::{PmdTree, Value};
use super::xpath::eval::{Focus, Machine, Seen};
use super::xpath::parse::{Expr, Parser};
use super::xpath::value::{Env, Item, Seq};
use super::xpath::vouched::{self, Facts};
use crate::engine::request::Request;
use crate::engine::source::SourceFile;
use crate::engine::{FileRule, Project, finding::Finding};
use crate::java::types::project::JavaProject;
use crate::java::types::scope::Resolver;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};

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

struct Scope {
    include: Vec<regex::Regex>,
    exclude: Vec<regex::Regex>,
}

impl Scope {
    fn of(rule: &Written) -> Result<Scope, regex::Error> {
        let whole = |patterns: &[String]| patterns.iter().map(|pattern| regex::Regex::new(&format!("^(?:{pattern})$"))).collect::<Result<Vec<_>, _>>();
        Ok(Scope { include: whole(&rule.include)?, exclude: whole(&rule.exclude)? })
    }

    /// A scope that covers every path, for a rule whose patterns cannot be read: PMD applies its own patterns
    /// to the rule it is handed back, so covering more files than needed is safe.
    fn everywhere() -> Scope {
        Scope { include: Vec::new(), exclude: Vec::new() }
    }

    fn covers(&self, path: &str) -> bool {
        !self.exclude.iter().any(|pattern| pattern.is_match(path)) || self.include.iter().any(|pattern| pattern.is_match(path))
    }
}

#[derive(serde::Deserialize, Clone)]
pub struct Property {
    #[serde(rename = "type", default)]
    pub kind: String,
    pub value: String,
}

struct Compiled {
    name: String,
    message: String,
    port: Option<super::coded::Port>,
    /// UnnecessaryWarningSuppression: runs after every other rule of a file.
    last: bool,
    values: BTreeMap<String, String>,
    query: Result<Expr, String>,
    suppress: Option<Result<Expr, String>>,
    properties: Env,
}

pub struct XPathRules {
    written: Vec<Written>,
    scopes: Vec<Scope>,
    /// Per rule: why a vouched rule is handed back whatever the file is, found when the list is read.
    held: Vec<Option<String>>,
    /// With `NP_XPATH_VOUCHED_OUT`: where to write what the rules used, and what they have used so far.
    recording: Option<(String, Mutex<Facts>)>,
    /// Per rule: files it ran on, nanoseconds, findings, and the first trouble it met.
    totals: Mutex<BTreeMap<String, (usize, u128, usize, Option<String>)>>,
    /// Whether `--rules` named `_XPath`; the request's custom Java rules (`custom`) run on the same tree either way.
    named: std::sync::OnceLock<bool>,
    custom: Option<std::sync::Arc<crate::custom::java::Active>>,
    /// Tells the compiled copies of two requests' rules apart.
    id: u64,
    /// The request's `--suppress-marker`.
    marker: String,
}

thread_local! {
    static COMPILED: RefCell<crate::engine::request::cache::Kept<Option<Rc<Vec<Compiled>>>>> = const { RefCell::new(crate::engine::request::cache::Kept::new()) };
}

/// The rule files read so far, by path, with the time each was last changed when it was read.
static READ: Mutex<Vec<(String, std::time::SystemTime, Arc<Vec<Written>>)>> = Mutex::new(Vec::new());

/// The rules of the request's `--xpath-rules` file, none without one. Requests that name the same file share one
/// reading of it while it stays unchanged.
fn written(request: &Request) -> Option<(String, Arc<Vec<Written>>)> {
    let path = request.text("--xpath-rules")?.to_string();
    let changed = std::fs::metadata(&path).and_then(|metadata| metadata.modified()).ok();
    let kept = READ.lock().unwrap_or_else(PoisonError::into_inner);
    let known = kept.iter().find(|(known, at, _)| *known == path && Some(*at) == changed).map(|(_, _, rules)| rules.clone());
    drop(kept);
    if let Some(rules) = known {
        return Some((path, rules));
    }
    let text = std::fs::read_to_string(&path).unwrap_or_else(|problem| refuse(&format!("cannot read {path}: {problem}")));
    let rules: Arc<Vec<Written>> = Arc::new(serde_json::from_str(&text).unwrap_or_else(|problem| refuse(&format!("{path} is no rule list: {problem}"))));
    if let Some(changed) = changed {
        let mut kept = READ.lock().unwrap_or_else(PoisonError::into_inner);
        kept.retain(|(known, _, _)| *known != path);
        kept.push((path.clone(), changed, rules.clone()));
    }
    Some((path, rules))
}

/// The name and message of each rule of the request's `--xpath-rules` file.
pub fn listed(request: &Request) -> Vec<(String, String)> {
    written(request).map(|(_, written)| written.iter().map(|rule| (rule.name.clone(), rule.message.clone())).collect()).unwrap_or_default()
}

impl XPathRules {
    /// The rules of `--xpath-rules` (a JSON list of name, xpath and message), narrowed by `--xpath-only` and the
    /// rule names `--rules` gives.
    pub fn from_env(request: &Request) -> Option<XPathRules> {
        let (path, written) = written(request)?;
        let mut written: Vec<Written> = written.as_ref().clone();
        if let Some(only) = crate::java::selection::of(request, "_XPath") {
            if let Some(unknown) = only.iter().find(|name| !written.iter().any(|rule| rule.name == **name)) {
                refuse(&format!("--xpath-only names {unknown}, which {path} does not list"));
            }
            written.retain(|rule| only.contains(&rule.name));
        }
        for rule in written.iter().filter(|rule| !rule.port.is_empty()) {
            if super::coded::port(&rule.port).is_none() {
                refuse(&format!("rule {} names {}, which has no port", rule.name, rule.port));
            }
        }
        let mut held = Vec::new();
        let mut recorded = Facts::default();
        let mut scopes = Vec::new();
        for rule in &written {
            let mut reason = None;
            let mut facts = Facts::default();
            let mut values = rule.properties.iter().map(|(name, property)| (name.as_str(), property.value.as_str()));
            match super::coded::property_problem(&rule.port, &mut values) {
                Some(problem) if rule.vouch => reason = Some(problem),
                Some(problem) => refuse(&format!("rule {}: {problem}", rule.name)),
                None => {}
            }
            if rule.port.is_empty() {
                match Parser::parse(&rule.xpath, rule.properties.keys().cloned().collect()) {
                    Ok((query, _)) => vouched::used(&query, &mut facts),
                    Err(problem) if rule.vouch => reason = Some(format!("query cannot be read: {problem}")),
                    Err(problem) => refuse(&format!("rule {} has a query that cannot be read: {problem}", rule.name)),
                }
                if !rule.suppress.trim().is_empty() {
                    match Parser::parse(&rule.suppress, Vec::new()) {
                        Ok((query, _)) => vouched::used(&query, &mut facts),
                        Err(problem) => reason = reason.or(Some(format!("suppress query cannot be read: {problem}"))),
                    }
                }
            }
            scopes.push(match Scope::of(rule) {
                Ok(scope) => scope,
                Err(problem) if rule.vouch => {
                    reason = reason.or(Some(format!("path pattern cannot be read: {problem}")));
                    Scope::everywhere()
                }
                Err(problem) => refuse(&format!("rule {} has a path pattern that cannot be read: {problem}", rule.name)),
            });
            if rule.vouch && reason.is_none() {
                reason = vouched::outside(&facts);
            }
            recorded.merge(facts);
            held.push(reason.filter(|_| rule.vouch));
        }
        let recording = crate::engine::settings::debug_value("xpath-vouched-out").map(|path| (path.to_string(), Mutex::new(recorded)));
        Some(XPathRules::made((written, scopes, held), recording, request))
    }

    /// No XPath rules: the tree is built for the custom Java rules alone.
    pub fn none(request: &Request) -> XPathRules {
        XPathRules::made((Vec::new(), Vec::new(), Vec::new()), None, request)
    }

    fn made((written, scopes, held): (Vec<Written>, Vec<Scope>, Vec<Option<String>>), recording: Option<(String, Mutex<Facts>)>, request: &Request) -> XPathRules {
        let (totals, custom, id) = (Mutex::new(BTreeMap::new()), request.custom_java.clone(), crate::engine::request::cache::next_number());
        let marker = super::suppress::marker(request);
        XPathRules { written, scopes, held, recording, totals, named: Default::default(), custom, id, marker }
    }

    fn compiled(&self) -> Rc<Vec<Compiled>> {
        COMPILED.with(|slot| {
            crate::engine::request::cache::for_request(slot, self.id)
                .get_or_insert_with(|| {
                    Rc::new(
                        self.written
                            .iter()
                            .map(|rule| Compiled {
                                name: rule.name.clone(),
                                message: rule.message.clone(),
                                port: super::coded::port(&rule.port),
                                last: rule.port == super::coded::suppressions::CLASS,
                                values: rule.properties.iter().map(|(name, property)| (name.clone(), property.value.clone())).collect(),
                                query: Parser::parse(&rule.xpath, rule.properties.keys().cloned().collect()).map(|(query, _)| query),
                                suppress: (!rule.suppress.trim().is_empty())
                                    .then(|| Parser::parse(&rule.suppress, Vec::new()).map(|(query, _)| query)),
                                properties: rule
                                    .properties
                                    .values()
                                    .enumerate()
                                    .map(|(slot, property)| {
                                        let value = match property.kind.as_str() {
                                            "Boolean" => Item::Flag(property.value.trim() == "true"),
                                            "Integer" | "Long" => Item::Whole(property.value.trim().parse().unwrap_or(0)),
                                            // A list is a sequence of its entries, written with commas between them.
                                            kind if kind.starts_with("List[") => {
                                                let entries = property.value.split(',').map(str::trim).filter(|entry| !entry.is_empty());
                                                return (slot as u32, super::xpath::value::Bound::Now(Seq::from(entries.map(Item::text).collect())));
                                            }
                                            _ => Item::text(&property.value),
                                        };
                                        (slot as u32, super::xpath::value::Bound::Now(Seq::One(value)))
                                    })
                                    .collect(),
                            })
                            .collect(),
                    )
                })
                .clone()
        })
    }
}

impl Drop for XPathRules {
    fn drop(&mut self) {
        if let Some((path, facts)) = &self.recording {
            let _ = std::fs::write(path, facts.lock().map(|facts| facts.text()).unwrap_or_default());
        }
        let Some(path) = crate::engine::settings::debug_value("xpath-stats") else { return };
        eprintln!("types and calls for rules: {} ms (all threads)", super::xpath::library::TYPE_NANOS.load(std::sync::atomic::Ordering::Relaxed) / 1_000_000);
        let totals = self.totals.lock().map(|totals| totals.clone()).unwrap_or_default();
        let rows: Vec<serde_json::Value> = totals
            .iter()
            .map(|(name, (files, nanos, findings, trouble))| {
                serde_json::json!({"rule": name, "files": files, "ms": *nanos as f64 / 1e6, "findings": findings, "trouble": trouble})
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
        let named = *self.named.get_or_init(|| only.is_some_and(|ids| ids.iter().any(|id| id == self.id())));
        named || crate::custom::java::active(self.custom.as_deref())
    }
    fn check(&self, _file: &SourceFile, _out: &mut Vec<Finding>) {}
    fn check_in(&self, file: &SourceFile, project: &Project, out: &mut Vec<Finding>) {
        let Some(project) = project.downcast_ref::<JavaProject>() else { return };
        let named = self.named.get().copied().unwrap_or(false);
        let _parents = crate::engine::source::ParentTable::of(file.tree.root_node());
        let scope = &crate::java::types::scope::FileScope::of(file);
        let resolver = Resolver::new(&project.index, file, scope);
        let tree = PmdTree::build(file, file.tree.root_node(), &resolver);
        if tree.nodes.is_empty() {
            return;
        }
        let quiet = super::suppress::Suppressions::of(file, &self.marker);
        let machine = Machine::new(&tree, file, &resolver);
        let root = Item::Node(0);
        let mut local: Vec<(usize, u128, usize, Option<String>)> = Vec::new();
        let rules = self.compiled();
        let usages = std::cell::OnceCell::new();
        let flow = std::cell::OnceCell::new();
        let mut last = None;
        crate::custom::java::run(self.custom.as_deref(), &machine, out);
        for (at, (rule, scope)) in rules.iter().zip(&self.scopes).enumerate().filter(|_| named) {
            if !scope.covers(&file.path) || rule.last {
                last = last.or(rule.last.then_some(at).filter(|_| scope.covers(&file.path)));
                local.push((0, 0, 0, None));
                continue;
            }
            let started = std::time::Instant::now();
            let mut found = 0;
            let mut suppress_trouble = None;
            if let Some(reason) = &self.held[at] {
                hand_back(file, &rule.name, out);
                local.push((0, 0, 0, Some(format!("handed back: {reason}"))));
                continue;
            }
            let before = out.len();
            let watching = self.written[at].vouch || self.recording.is_some();
            let mut images = BTreeSet::new();
            if let Some(port) = rule.port {
                let ctx = super::coded::ctx::Ctx { tree: &tree, file, machine: &machine, properties: &rule.values, usages: &usages, flow: &flow };
                let mut hits = Vec::new();
                port(&ctx, &mut hits);
                for hit in hits {
                    let place = |key: &str| ctx.whole(hit.node, key).unwrap_or(0) as usize;
                    if !quiet.idle() && quiet.hides(&tree, file, &resolver, hit.node, place("BeginLine"), &rule.name) {
                        continue;
                    }
                    if let Some(Ok(suppress)) = &rule.suppress {
                        if dropped_by(&machine, suppress, &Item::Node(hit.node), &mut suppress_trouble) {
                            continue;
                        }
                    }
                    let pattern = hit.message.as_deref().unwrap_or(&rule.message);
                    let message = super::coded::expanded(&ctx, super::coded::formatted(pattern, &hit.args), hit.node);
                    out.push(Finding { file: file.path.clone(), line: place("BeginLine"), column: place("BeginColumn"), rule: rule.name.clone(), message, symbol: None, priority: None, arguments: None, end: None });
                    found += 1;
                }
                crash_row(file, &rule.name, &suppress_trouble, out);
                local.push((1, started.elapsed().as_nanos(), found, suppress_trouble));
                continue;
            }
            let mut trouble = None;
            *machine.seen.borrow_mut() = watching.then(Seen::default);
            match &rule.query {
                Err(problem) => trouble = Some(format!("not parsed: {problem}")),
                Ok(query) => {
                    let mut env: Env = rule.properties.clone();
                    let result = machine.eval(query, &Focus { item: Some(&root), position: 1, size: 1 }, &mut env);
                    trouble = machine.trouble.borrow_mut().take();
                    if let Some(trouble) = &trouble {
                        // PMD reports no findings of a rule for a file on which the query fails.
                        out.push(Finding { file: file.path.clone(), line: 0, column: 0, rule: format!("!{}", rule.name), message: trouble.clone(), symbol: None, priority: None, arguments: None, end: None });
                    }
                    for item in result.items().iter().filter(|_| trouble.is_none()) {
                        let Item::Node(id) = item else { continue };
                        let place = |key: &str| match tree.attribute(file, *id, key) {
                            Some(Value::Whole(whole)) => whole as usize,
                            _ => 0,
                        };
                        if !quiet.idle() && quiet.hides(&tree, file, &resolver, *id, place("BeginLine"), &rule.name) {
                            continue;
                        }
                        if let Some(Ok(suppress)) = &rule.suppress {
                            if dropped_by(&machine, suppress, item, &mut suppress_trouble) {
                                continue;
                            }
                        }
                        if watching && rule.message.contains("{0}") {
                            images.insert(tree.nodes[*id as usize].name.to_string());
                        }
                        out.push(Finding {
                            file: file.path.clone(),
                            line: place("BeginLine"),
                            column: place("BeginColumn"),
                            rule: rule.name.clone(),
                            message: formatted(&rule.message, tree.image(*id).as_deref()),
                            symbol: None,
                            priority: None, arguments: None, end: None,
                        });
                        found += 1;
                    }
                }
            }
            crash_row(file, &rule.name, &suppress_trouble, out);
            if let Some(seen) = machine.seen.borrow_mut().take() {
                // A reason drops what the rule found on this file, crash rows included, and PMD runs it instead.
                if let Some(reason) = Some(&self.written[at]).filter(|rule| rule.vouch).and_then(|_| vouched::outside_seen(&seen, &images)) {
                    out.truncate(before);
                    hand_back(file, &rule.name, out);
                    local.push((1, started.elapsed().as_nanos(), 0, Some(format!("handed back: {reason}"))));
                    continue;
                }
                if let Some((_, facts)) = &self.recording {
                    if let Ok(mut facts) = facts.lock() {
                        facts.take(&seen);
                        facts.images.extend(images);
                    }
                }
            }
            local.push((1, started.elapsed().as_nanos(), found, trouble.or(suppress_trouble)));
        }
        if let Some(at) = last {
            let started = std::time::Instant::now();
            let rule = &rules[at];
            let ctx = super::coded::ctx::Ctx { tree: &tree, file, machine: &machine, properties: &rule.values, usages: &usages, flow: &flow };
            let found = super::coded::suppressions::report(&ctx, &quiet, &rule.name, out);
            local[at] = (1, started.elapsed().as_nanos(), found, None);
        }
        if let Some(limit) = crate::engine::settings::debug_value("slow-xpath").and_then(|limit| limit.parse::<u128>().ok()) {
            let spent: u128 = local.iter().map(|(_, nanos, _, _)| nanos / 1_000_000).sum();
            if spent > limit {
                let worst = rules.iter().zip(&local).max_by_key(|(_, (_, nanos, _, _))| *nanos).map(|(rule, _)| rule.name.as_str()).unwrap_or_default();
                eprintln!("slow: {spent} ms {} (most in {worst})", file.path);
            }
        }
        if let Ok(mut totals) = self.totals.lock() {
            for (rule, (files, nanos, found, trouble)) in rules.iter().zip(local) {
                let entry = totals.entry(rule.name.clone()).or_insert((0, 0, 0, None));
                entry.0 += files;
                entry.1 += nanos;
                entry.2 += found;
                if entry.3.is_none() {
                    entry.3 = trouble.map(|trouble| format!("{}: {trouble}", file.path));
                }
            }
        }
    }
}

/// Whether `violationSuppressXPath` drops a finding on `item`. PMD drops the finding as well when the query fails
/// (it records a processing error and keeps the rule's other findings), so a failure counts as a hit here:
/// an error, or an item that is not a node (`string(...) = 'x'` is a boolean, which PMD refuses).
fn dropped_by(machine: &Machine, suppress: &Expr, item: &Item, trouble: &mut Option<String>) -> bool {
    let selected = machine.eval(suppress, &Focus { item: Some(item), position: 1, size: 1 }, &mut Env::default());
    let failure = machine.trouble.borrow_mut().take().or_else(|| {
        selected.items().iter().any(|selected| !matches!(selected, Item::Doc | Item::Node(_) | Item::Attr(..))).then(|| "XPath rule expression returned a non-node".to_string())
    });
    let dropped = failure.is_some() || !selected.items().is_empty();
    if let Some(failure) = failure {
        trouble.get_or_insert(format!("violationSuppressXPath: {failure}"));
    }
    dropped
}

/// The row that tells the orchestrator a vouched rule is not answered here: PMD runs it on this file.
fn hand_back(file: &SourceFile, rule: &str, out: &mut Vec<Finding>) {
    out.push(Finding { file: file.path.clone(), line: 0, column: 0, rule: "_HandBack".to_string(), message: rule.to_string(), symbol: None, priority: None, arguments: None, end: None });
}

/// The crash row PMD's processing error becomes: one per rule and file, however many findings it dropped.
fn crash_row(file: &SourceFile, rule: &str, trouble: &Option<String>, out: &mut Vec<Finding>) {
    if let Some(trouble) = trouble {
        out.push(Finding { file: file.path.clone(), line: 0, column: 0, rule: format!("!{rule}"), message: trouble.clone(), symbol: None, priority: None, arguments: None, end: None });
    }
}

/// A rule message as PMD prints it: `java.text.MessageFormat` reads it with the image of the node as its one
/// argument, so `{0}` is the image, a lone `'` starts or ends literal text and `''` is one `'`.
fn formatted(pattern: &str, image: Option<&str>) -> String {
    let mut out = String::with_capacity(pattern.len());
    let mut literal = false;
    let mut rest = pattern;
    while let Some(next) = rest.chars().next() {
        if let Some(after) = rest.strip_prefix("''") {
            out.push('\'');
            rest = after;
        } else if next == '\'' {
            literal = !literal;
            rest = &rest[1..];
        } else if let Some(after) = rest.strip_prefix("{0}").filter(|_| !literal) {
            out.push_str(image.unwrap_or("null"));
            rest = after;
        } else {
            out.push(next);
            rest = &rest[next.len_utf8()..];
        }
    }
    out
}

fn refuse(problem: &str) -> ! {
    crate::engine::stop::stop(2, &format!("nitpicker-engine: {problem}"))
}
