//! Custom rules for Java, run on the PMD-shaped tree the XPath rules use: compiled once, each rule visits only the
//! nodes of the kinds it can match, and each `xpath` query runs once per file.
mod eval;
pub mod pattern;
mod run;

use super::language::Language;
use super::matcher::{self, Matcher, Relation};
use super::rule::Rule;
use crate::engine::request::cache::Kept;
use crate::java::pmd::xpath::parse::{Expr, Parser};
use pattern::Pat;
pub use run::run;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;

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
    static COMPILED: RefCell<Kept<Option<Rc<Rules>>>> = const { RefCell::new(Kept::new()) };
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
    if let Ok(real) = std::fs::canonicalize(&absolute)
        && real != absolute
    {
        roots.push(real);
    }
    roots
}

fn compiled(active: &Active) -> Rc<Rules> {
    COMPILED.with(|slot| {
        crate::engine::request::cache::for_request(slot, active.id)
            .get_or_insert_with(|| {
                let mut queries = Vec::new();
                let rules = active.rules.iter().map(|rule| compile(rule, &mut queries)).collect();
                Rc::new(Rules { rules, queries })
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

/// Writes time and findings per rule to the file `--debug custom-stats` names, one tab-separated line per rule.
pub fn write_stats(active: Option<&Active>) {
    if let Some((active, stats)) = active.and_then(|active| Some((active, active.stats.as_ref()?))) {
        let rules = active.rules.iter().map(|rule| format!("custom/{}", rule.id));
        super::language::write_stats(rules.zip(stats));
    }
}
