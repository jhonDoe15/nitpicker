//! Custom rules for Java, run on the PMD-shaped tree the XPath rules use: compiled once, each rule visits only the
//! nodes of the kinds it can match, and each `xpath` query runs once per file.
mod eval;
pub mod pattern;

use super::language::Language;
use super::matcher::{self, Matcher, Relation};
use super::rule::Rule;
use crate::custom::plugin::host::{Lines, Tree};
use crate::custom::plugin::rules::Session;
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::java::pmd::tree::{PmdTree, ROOT, Value};
use crate::java::pmd::xpath::eval::Machine;
use crate::java::pmd::xpath::parse::{Expr, Parser};
use pattern::Pat;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

pub enum M {
    Kind(String),
    Regex(regex::Regex),
    Pattern(Box<Pat>),
    XPath(usize),
    Relation(Relation, Option<Box<M>>, Stop),
    All(Vec<M>),
    Any(Vec<M>),
    Not(Box<M>),
    Ref(usize),
    Type(String, bool),
    Annotated(String),
}

pub enum Stop {
    Neighbor,
    End,
    At(Box<M>),
}

/// The nodes a rule is tried on: those of some kinds, those a query of the rule selects, or every node.
enum Visit {
    Kinds(Vec<String>),
    Query(usize),
    Anywhere,
}

pub struct Compiled {
    pub id: String,
    message: String,
    matcher: M,
    define: Vec<M>,
    constraints: Vec<(String, M)>,
    report: Option<String>,
    include: Vec<regex::Regex>,
    exclude: Vec<regex::Regex>,
    visit: Visit,
    plugin: Option<std::sync::Arc<crate::custom::plugin::Plugin>>,
}

/// The rules of a request as read, shared by every thread; each thread compiles its own copy, since parsed queries
/// and patterns are not shared between threads.
pub struct Active {
    /// Tells the copies of two requests apart.
    id: u64,
    rules: Vec<Rule>,
    /// Nanoseconds and findings per rule, kept when `--debug custom-stats` names a file.
    stats: Option<Vec<(AtomicU64, AtomicU64)>>,
    /// The folders the `files` globs are matched from, as given and resolved; the working folder without any.
    roots: Vec<std::path::PathBuf>,
}

pub struct Rules {
    rules: Vec<Compiled>,
    /// Every `xpath` query of every rule, parsed once.
    queries: Vec<Expr>,
}

thread_local! {
    static COMPILED: std::cell::RefCell<crate::engine::request::cache::Kept<Option<std::rc::Rc<Rules>>>> = const { std::cell::RefCell::new(crate::engine::request::cache::Kept::new()) };
}

fn convert(matcher: &Matcher, names: &[String], queries: &mut Vec<Expr>) -> M {
    match matcher {
        Matcher::Kind(kind) => M::Kind(kind.clone()),
        Matcher::Regex(regex) => M::Regex(regex.clone()),
        Matcher::Pattern(written) => M::Pattern(Box::new(
            pattern::compile(written).expect("checked when the rule was read"),
        )),
        Matcher::XPath(query) => {
            queries.push(
                Parser::parse(query, Vec::new())
                    .expect("checked when the rule was read")
                    .0,
            );
            M::XPath(queries.len() - 1)
        }
        Matcher::Relation(relation, related) => {
            let stop = match &related.stop {
                matcher::Stop::Neighbor => Stop::Neighbor,
                matcher::Stop::End => Stop::End,
                matcher::Stop::At(inner) => Stop::At(Box::new(convert(inner, names, queries))),
            };
            M::Relation(
                *relation,
                related
                    .matcher
                    .as_ref()
                    .map(|inner| Box::new(convert(inner, names, queries))),
                stop,
            )
        }
        Matcher::All(list) => M::All(list.iter().map(|inner| convert(inner, names, queries)).collect()),
        Matcher::Any(list) => M::Any(list.iter().map(|inner| convert(inner, names, queries)).collect()),
        Matcher::Not(inner) => M::Not(Box::new(convert(inner, names, queries))),
        Matcher::Ref(name) => M::Ref(
            names
                .iter()
                .position(|defined| defined == name)
                .expect("checked when the rule was read"),
        ),
        Matcher::Type { name, exact } => M::Type(name.clone(), *exact),
        Matcher::Annotated(name) => M::Annotated(name.clone()),
        Matcher::Imports { .. } => unreachable!("refused for Java when the rule was read"),
    }
}

/// The node kinds a matcher can match, or none when it can match any kind.
fn kinds(matcher: &M, define: &[M]) -> Option<Vec<String>> {
    match matcher {
        M::Kind(kind) => Some(vec![kind.clone()]),
        M::Pattern(pattern) => pattern
            .kinds()
            .map(|kinds| kinds.into_iter().map(str::to_string).collect()),
        M::All(list) => list
            .iter()
            .filter_map(|inner| kinds(inner, define))
            .min_by_key(Vec::len),
        M::Any(list) => list
            .iter()
            .map(|inner| kinds(inner, define))
            .collect::<Option<Vec<_>>>()
            .map(|all| all.concat()),
        M::Ref(index) => kinds(&define[*index], define),
        _ => None,
    }
}

/// A query the node must be selected by for the matcher to match it.
fn query(matcher: &M, define: &[M]) -> Option<usize> {
    match matcher {
        M::XPath(index) => Some(*index),
        M::All(list) => list.iter().find_map(|inner| query(inner, define)),
        M::Ref(index) => query(&define[*index], define),
        _ => None,
    }
}

fn compile(rule: &Rule, queries: &mut Vec<Expr>) -> Compiled {
    let names: Vec<String> = rule.define.iter().map(|(name, _)| name.clone()).collect();
    let define: Vec<M> = rule
        .define
        .iter()
        .map(|(_, matcher)| convert(matcher, &names, queries))
        .collect();
    let constraints = rule
        .constraints
        .iter()
        .map(|(name, matcher)| (name.clone(), convert(matcher, &names, queries)))
        .collect();
    let matcher = convert(&rule.matcher, &names, queries);
    let visit = match (kinds(&matcher, &define), query(&matcher, &define)) {
        (Some(mut found), _) => {
            found.sort();
            found.dedup();
            Visit::Kinds(found)
        }
        (None, Some(index)) => Visit::Query(index),
        (None, None) => Visit::Anywhere,
    };
    Compiled {
        id: format!("custom/{}", rule.id),
        message: rule.message.clone(),
        matcher,
        define,
        constraints,
        report: rule.report.clone(),
        include: rule.include.iter().map(|pattern| super::glob(pattern)).collect(),
        exclude: rule.exclude.iter().map(|pattern| super::glob(pattern)).collect(),
        visit,
        plugin: rule.loaded.clone(),
    }
}

/// The Java rules of `rules`, for the request whose files they check; their `files` globs are matched on paths
/// relative to `root`, the working folder without one.
pub fn activate(rules: Vec<Rule>, root: Option<std::path::PathBuf>) -> Arc<Active> {
    let rules: Vec<Rule> = rules
        .into_iter()
        .filter(|rule| rule.language == Language::Java)
        .collect();
    let stats = crate::engine::settings::debug_value("custom-stats")
        .map(|_| rules.iter().map(|_| Default::default()).collect());
    Arc::new(Active {
        id: crate::engine::request::cache::next_number(),
        rules,
        stats,
        roots: roots_of(root),
    })
}

fn roots_of(root: Option<std::path::PathBuf>) -> Vec<std::path::PathBuf> {
    let Some(root) = root else { return Vec::new() };
    let absolute = if root.is_absolute() {
        root.clone()
    } else {
        std::env::current_dir().map_or(root.clone(), |here| here.join(&root))
    };
    let mut roots = vec![absolute.clone()];
    if let Ok(real) = std::fs::canonicalize(&absolute) {
        if real != absolute {
            roots.push(real);
        }
    }
    roots
}

fn compiled(active: &Active) -> std::rc::Rc<Rules> {
    COMPILED.with(|slot| {
        crate::engine::request::cache::for_request(slot, active.id)
            .get_or_insert_with(|| {
                let mut queries = Vec::new();
                let rules = active.rules.iter().map(|rule| compile(rule, &mut queries)).collect();
                std::rc::Rc::new(Rules { rules, queries })
            })
            .clone()
    })
}

/// Whether the request has a custom Java rule.
pub fn active(active: Option<&Active>) -> bool {
    active.is_some_and(|active| !active.rules.is_empty())
}

fn applies(rule: &Compiled, path: &str) -> bool {
    super::applies(&rule.include, &rule.exclude, path)
}

/// Where the whole node ends, after its last character: a declaration is reported at its keyword, but its code runs on.
fn node_end(tree: &PmdTree, file: &SourceFile, id: u32) -> (usize, usize) {
    let node = &tree.nodes[id as usize];
    if node.parent == ROOT && node.end > 0 {
        let (line, column) = tree.place(file, node.end - 1);
        return (line, column + 1);
    }
    tree.place(file, node.end)
}

/// The nodes a plugin rule's plugin reports on a node its match accepts, with their messages, or none once the
/// plugin has stopped on this file.
fn plugin_reports(
    eval: &eval::Eval,
    session: &mut Session,
    (tree, lines): (&dyn Tree, &Lines),
    node: u32,
) -> Vec<(u32, String)> {
    let Some(env) = eval.matched(node) else {
        return Vec::new();
    };
    let captures: Vec<(String, Vec<u32>)> = env
        .iter()
        .map(|(name, taken)| (name.to_string(), taken.nodes.clone()))
        .collect();
    let Some(reports) = session.check(tree, lines, &captures, node) else {
        return Vec::new();
    };
    reports
        .iter()
        .map(|report| (report.node, eval.message(&env, &report.captures)))
        .collect()
}

/// Runs every Java custom rule that applies to the file on its PMD-shaped tree. A rule whose query cannot be
/// answered, or whose plugin stops, takes back its findings on the file and leaves one `!custom/<id>` row.
pub fn run(active: Option<&Active>, machine: &Machine, out: &mut Vec<Finding>) {
    let Some(active) = active.filter(|active| !active.rules.is_empty()) else {
        return;
    };
    let compiled = compiled(active);
    let (tree, file) = (machine.tree, machine.file);
    let path = super::shown_in(&file.path, &active.roots);
    let selected: Vec<std::cell::OnceCell<Result<Vec<u32>, String>>> =
        compiled.queries.iter().map(|_| Default::default()).collect();
    let lines = std::cell::OnceCell::new();
    let pmd = crate::custom::plugin::java::Pmd { machine };
    for (index, rule) in compiled
        .rules
        .iter()
        .enumerate()
        .filter(|(_, rule)| applies(rule, &path))
    {
        let started = active.stats.as_ref().map(|_| std::time::Instant::now());
        let eval = eval::Eval {
            rule,
            machine,
            queries: &compiled.queries,
            selected: &selected,
            trouble: Default::default(),
        };
        let nodes: Vec<u32> = match &rule.visit {
            Visit::Kinds(kinds) => {
                let mut nodes: Vec<u32> = kinds
                    .iter()
                    .filter_map(|kind| tree.named.get(kind.as_str()))
                    .flatten()
                    .copied()
                    .collect();
                nodes.sort_unstable();
                nodes
            }
            Visit::Query(query) => eval.selected(*query).unwrap_or_default(),
            Visit::Anywhere => (0..tree.nodes.len() as u32).collect(),
        };
        let mut session = rule.plugin.as_deref().map(Session::begin);
        let before = out.len();
        for node in nodes {
            let reports = match &mut session {
                Some(session) => plugin_reports(
                    &eval,
                    session,
                    (&pmd, lines.get_or_init(|| Lines::of(&file.text))),
                    node,
                ),
                None => eval.report(node).into_iter().collect(),
            };
            for (at, message) in reports {
                let place = |key: &str| match tree.attribute(file, at, key) {
                    Some(Value::Whole(whole)) => whole as usize,
                    _ => 0,
                };
                let end = Some(node_end(tree, file, at));
                out.push(Finding {
                    file: file.path.clone(),
                    line: place("BeginLine"),
                    column: place("BeginColumn"),
                    rule: rule.id.clone(),
                    message,
                    symbol: None,
                    priority: None,
                    arguments: None,
                    end,
                });
            }
        }
        if let Some(trouble) = eval
            .trouble
            .take()
            .or_else(|| session.and_then(|mut session| session.stopped.take()))
        {
            out.truncate(before);
            out.push(Finding {
                file: file.path.clone(),
                line: 0,
                column: 0,
                rule: format!("!{}", rule.id),
                message: trouble,
                symbol: None,
                priority: None,
                arguments: None,
                end: None,
            });
        }
        if let (Some(stats), Some(started)) = (&active.stats, started) {
            stats[index]
                .0
                .fetch_add(started.elapsed().as_nanos() as u64, Ordering::Relaxed);
            stats[index].1.fetch_add((out.len() - before) as u64, Ordering::Relaxed);
        }
    }
}

/// Writes time and findings per rule to the file `--debug custom-stats` names, one tab-separated line per rule.
pub fn write_stats(active: Option<&Active>) {
    let (Some(active), Some(path)) = (active, crate::engine::settings::debug_value("custom-stats")) else {
        return;
    };
    let Some(stats) = &active.stats else { return };
    let lines: String = active
        .rules
        .iter()
        .zip(stats)
        .map(|(rule, (nanos, found))| {
            format!(
                "custom/{}\t{:.3}\t{}\n",
                rule.id,
                nanos.load(Ordering::Relaxed) as f64 / 1e6,
                found.load(Ordering::Relaxed)
            )
        })
        .collect();
    let _ = std::fs::write(path, format!("rule\tms\tfindings\n{lines}"));
}
