//! Custom rules for TypeScript and JavaScript, run in the `typescript-lint` file pass on the ESTree view the ported
//! rules share: compiled once, indexed by the kind of node each rule can match, and walked once per file.
mod eval;
pub(crate) mod imports;
mod pattern;
mod types;

use super::language::Language;
use super::matcher::{self, Matcher, Relation};
use super::rule::Rule;
use crate::typescript::rules::Context;
use crate::typescript::rules::support::view::View;
use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

pub enum M {
    Kind(String),
    Regex(regex::Regex),
    Pattern(View, u32),
    Relation(Relation, Option<Box<M>>, Stop, Option<String>),
    All(Vec<M>),
    Any(Vec<M>),
    Not(Box<M>),
    Ref(usize),
    Imports(String, Option<String>),
    Type(String, bool),
}

pub enum Stop {
    Neighbor,
    End,
    At(Box<M>),
}

pub struct Compiled {
    pub id: String,
    typed: bool,
    /// Whether the rule asks for types, so that it runs in the typed pass and not in the untyped one.
    needs_types: bool,
    message: String,
    matcher: M,
    define: Vec<M>,
    constraints: Vec<(String, M)>,
    report: Option<String>,
    include: Vec<regex::Regex>,
    exclude: Vec<regex::Regex>,
}

pub struct Rules {
    pub rules: Vec<Compiled>,
    by_kind: HashMap<String, Vec<usize>>,
    anywhere: Vec<usize>,
    /// Nanoseconds and findings per rule, kept when `NP_CUSTOM_STATS` names a file.
    stats: Option<Vec<(AtomicU64, AtomicU64)>>,
}

static ACTIVE: OnceLock<Rules> = OnceLock::new();

fn convert(matcher: Matcher, names: &[String], typed: bool) -> M {
    match matcher {
        Matcher::Kind(kind) => M::Kind(kind),
        Matcher::Regex(regex) => M::Regex(regex),
        Matcher::Pattern(pattern) => {
            let (view, root) = super::language::typescript::compile(&pattern.source, typed).expect("checked when the rule was read");
            M::Pattern(view, root)
        }
        Matcher::Imports { module, name } => M::Imports(module, name),
        Matcher::Type { name, exact } => M::Type(name, exact),
        Matcher::XPath(_) | Matcher::Annotated(_) => unreachable!("refused for TypeScript when the rule was read"),
        Matcher::Relation(relation, related) => {
            let related = *related;
            let stop = match related.stop {
                matcher::Stop::Neighbor => Stop::Neighbor,
                matcher::Stop::End => Stop::End,
                matcher::Stop::At(inner) => Stop::At(Box::new(convert(*inner, names, typed))),
            };
            M::Relation(relation, related.matcher.map(|inner| Box::new(convert(inner, names, typed))), stop, related.field)
        }
        Matcher::All(list) => M::All(list.into_iter().map(|inner| convert(inner, names, typed)).collect()),
        Matcher::Any(list) => M::Any(list.into_iter().map(|inner| convert(inner, names, typed)).collect()),
        Matcher::Not(inner) => M::Not(Box::new(convert(*inner, names, typed))),
        Matcher::Ref(name) => M::Ref(names.iter().position(|defined| *defined == name).expect("checked when the rule was read")),
    }
}

/// The node kinds a matcher can match, or none when it can match any kind.
fn kinds(matcher: &M, define: &[M]) -> Option<Vec<String>> {
    match matcher {
        M::Kind(kind) => Some(vec![kind.clone()]),
        M::Pattern(view, root) => pattern::kind(view.at(*root)).map(|kind| vec![kind.to_string()]),
        M::All(list) => list.iter().filter_map(|inner| kinds(inner, define)).min_by_key(Vec::len),
        M::Any(list) => list.iter().map(|inner| kinds(inner, define)).collect::<Option<Vec<_>>>().map(|all| all.concat()),
        M::Ref(index) => kinds(&define[*index], define),
        _ => None,
    }
}

fn compile(rule: Rule) -> Compiled {
    let typed = rule.language == Language::TypeScript;
    let needs_types = rule.needs_types();
    let names: Vec<String> = rule.define.iter().map(|(name, _)| name.clone()).collect();
    let define = rule.define.into_iter().map(|(_, matcher)| convert(matcher, &names, typed)).collect();
    let constraints = rule.constraints.into_iter().map(|(name, matcher)| (name, convert(matcher, &names, typed))).collect();
    Compiled {
        id: format!("custom/{}", rule.id),
        typed,
        needs_types,
        message: rule.message,
        matcher: convert(rule.matcher, &names, typed),
        define,
        constraints,
        report: rule.report,
        include: rule.include.iter().map(|pattern| super::glob(pattern)).collect(),
        exclude: rule.exclude.iter().map(|pattern| super::glob(pattern)).collect(),
    }
}

/// Compiles the TypeScript and JavaScript rules of `rules` for every file this run lints.
pub fn activate(rules: Vec<Rule>) -> usize {
    let rules: Vec<Compiled> = rules.into_iter().filter(|rule| matches!(rule.language, Language::TypeScript | Language::JavaScript)).map(compile).collect();
    let (mut by_kind, mut anywhere) = (HashMap::<String, Vec<usize>>::new(), Vec::new());
    for (index, rule) in rules.iter().enumerate() {
        match kinds(&rule.matcher, &rule.define) {
            Some(mut found) => {
                found.sort();
                found.dedup();
                found.into_iter().for_each(|kind| by_kind.entry(kind).or_default().push(index));
            }
            None => anywhere.push(index),
        }
    }
    let stats = crate::engine::settings::debug_value("custom-stats").map(|_| rules.iter().map(|_| Default::default()).collect());
    let count = rules.len();
    let _ = ACTIVE.set(Rules { rules, by_kind, anywhere, stats });
    count
}

/// Whether the file is TypeScript, and its reported path with forward slashes and no leading `./`.
fn file(path: &str, display: &str) -> (bool, String) {
    let lower = path.to_ascii_lowercase();
    let typescript = [".ts", ".tsx", ".mts", ".cts"].iter().any(|extension| lower.ends_with(extension));
    let display = display.replace('\\', "/");
    (typescript, display.trim_start_matches("./").to_string())
}

fn applies(rule: &Compiled, (typescript, display): &(bool, String), typed: bool) -> bool {
    rule.typed == *typescript
        && rule.needs_types == typed
        && (rule.include.is_empty() || rule.include.iter().any(|pattern| pattern.is_match(display)))
        && !rule.exclude.iter().any(|pattern| pattern.is_match(display))
}

/// Whether a custom rule of the untyped pass, or of the typed pass, runs on a file of this path, so the file needs
/// the ESTree view.
pub fn targets(path: &str, display: &str, typed: bool) -> bool {
    let file = file(path, display);
    ACTIVE.get().is_some_and(|active| active.rules.iter().any(|rule| applies(rule, &file, typed)))
}

/// Whether a custom rule asks for types, so that the typed pass runs.
pub fn needs_types() -> bool {
    ACTIVE.get().is_some_and(|active| active.rules.iter().any(|rule| rule.needs_types))
}

/// Runs every custom rule that applies to the file, in one walk over its nodes.
pub fn run(context: &mut Context) {
    let (Some(active), Some((view, scopes))) = (ACTIVE.get(), context.estree) else { return };
    let file = file(context.file.path, context.display());
    let typed = context.types.is_some();
    let on: Vec<bool> = active.rules.iter().map(|rule| applies(rule, &file, typed)).collect();
    if !on.contains(&true) {
        return;
    }
    let text = context.file.text;
    let siblings = eval::Siblings::default();
    for node in view.nodes() {
        let indexed = active.by_kind.get(node.kind()).map(Vec::as_slice).unwrap_or_default();
        for &index in indexed.iter().chain(&active.anywhere).filter(|index| on[**index]) {
            let rule = &active.rules[index];
            let started = active.stats.as_ref().map(|_| std::time::Instant::now());
            let found = eval::Eval { rule, text, siblings: &siblings, scopes, types: context.types }.report(node);
            if let (Some(stats), Some(started)) = (&active.stats, started) {
                stats[index].0.fetch_add(started.elapsed().as_nanos() as u64, Ordering::Relaxed);
                stats[index].1.fetch_add(u64::from(found.is_some()), Ordering::Relaxed);
            }
            if let Some((start, end, message)) = found {
                context.report_range(&rule.id, start, Some(end), message);
            }
        }
    }
}

/// Writes time and findings per rule to the file `NP_CUSTOM_STATS` names, one tab-separated line per rule.
pub fn write_stats() {
    let (Some(active), Some(path)) = (ACTIVE.get(), crate::engine::settings::debug_value("custom-stats")) else { return };
    let Some(stats) = &active.stats else { return };
    let lines: String = active
        .rules
        .iter()
        .zip(stats)
        .map(|(rule, (nanos, found))| format!("{}\t{:.3}\t{}\n", rule.id, nanos.load(Ordering::Relaxed) as f64 / 1e6, found.load(Ordering::Relaxed)))
        .collect();
    let _ = std::fs::write(path, format!("rule\tms\tfindings\n{lines}"));
}
