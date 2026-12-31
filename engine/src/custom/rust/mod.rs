//! Custom rules for Rust, run on the tree of `crate::rust::tree`: compiled once per thread, each rule visits only
//! the nodes of the kinds it can match.
mod eval;
pub mod pattern;

use super::language::Language;
use super::matcher::{self, Matcher, Relation};
use super::rule::Rule;
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::tree::RustTree;
use pattern::Pat;
use std::sync::OnceLock;

pub enum M {
    Kind(String),
    Regex(regex::Regex),
    Pattern(Box<Pat>),
    Relation(Relation, Option<Box<M>>, Stop, Option<String>),
    All(Vec<M>),
    Any(Vec<M>),
    Not(Box<M>),
    Ref(usize),
}

pub enum Stop {
    Neighbor,
    End,
    At(Box<M>),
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
    /// The kinds of node the rule can match; none for any kind.
    kinds: Option<Vec<String>>,
}

static ACTIVE: OnceLock<Vec<Rule>> = OnceLock::new();

thread_local! {
    static COMPILED: std::cell::OnceCell<std::rc::Rc<Vec<Compiled>>> = const { std::cell::OnceCell::new() };
}

fn convert(matcher: &Matcher, names: &[String], language: Language) -> M {
    match matcher {
        Matcher::Kind(kind) => M::Kind(kind.clone()),
        Matcher::Regex(regex) => M::Regex(regex.clone()),
        Matcher::Pattern(written) => {
            let parse = if language == Language::Python {
                pattern::python
            } else {
                pattern::compile
            };
            let Ok(pattern) = parse(written) else {
                unreachable!("checked when the rule was read")
            };
            M::Pattern(Box::new(pattern))
        }
        Matcher::Relation(relation, related) => {
            let stop = match &related.stop {
                matcher::Stop::Neighbor => Stop::Neighbor,
                matcher::Stop::End => Stop::End,
                matcher::Stop::At(inner) => Stop::At(Box::new(convert(inner, names, language))),
            };
            let matcher = related
                .matcher
                .as_ref()
                .map(|inner| Box::new(convert(inner, names, language)));
            M::Relation(*relation, matcher, stop, related.field.clone())
        }
        Matcher::All(list) => M::All(list.iter().map(|inner| convert(inner, names, language)).collect()),
        Matcher::Any(list) => M::Any(list.iter().map(|inner| convert(inner, names, language)).collect()),
        Matcher::Not(inner) => M::Not(Box::new(convert(inner, names, language))),
        Matcher::Ref(name) => M::Ref(
            names
                .iter()
                .position(|defined| defined == name)
                .expect("checked when the rule was read"),
        ),
        Matcher::XPath(_) | Matcher::Imports { .. } | Matcher::Type { .. } | Matcher::Annotated(_) => {
            unreachable!("refused for Rust when the rule was read")
        }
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

pub(crate) fn compile(rule: &Rule) -> Compiled {
    let names: Vec<String> = rule.define.iter().map(|(name, _)| name.clone()).collect();
    let define: Vec<M> = rule
        .define
        .iter()
        .map(|(_, matcher)| convert(matcher, &names, rule.language))
        .collect();
    let constraints = rule
        .constraints
        .iter()
        .map(|(name, matcher)| (name.clone(), convert(matcher, &names, rule.language)))
        .collect();
    let matcher = convert(&rule.matcher, &names, rule.language);
    let kinds = kinds(&matcher, &define);
    Compiled {
        id: format!("custom/{}", rule.id),
        message: rule.message.clone(),
        matcher,
        define,
        constraints,
        report: rule.report.clone(),
        include: rule.include.iter().map(|pattern| super::glob(pattern)).collect(),
        exclude: rule.exclude.iter().map(|pattern| super::glob(pattern)).collect(),
        kinds,
    }
}

/// Keeps the Rust rules of `rules` for every file this run checks.
pub fn activate(rules: Vec<Rule>) -> usize {
    let rules: Vec<Rule> = rules
        .into_iter()
        .filter(|rule| rule.language == Language::Rust)
        .collect();
    let count = rules.len();
    let _ = ACTIVE.set(rules);
    count
}

pub fn active() -> bool {
    ACTIVE.get().is_some_and(|rules| !rules.is_empty())
}

fn compiled(rules: &[Rule]) -> std::rc::Rc<Vec<Compiled>> {
    COMPILED.with(|slot| {
        slot.get_or_init(|| std::rc::Rc::new(rules.iter().map(compile).collect()))
            .clone()
    })
}

fn applies(rule: &Compiled, path: &str) -> bool {
    super::applies(&rule.include, &rule.exclude, path)
}

/// Runs every Rust custom rule that applies to the file.
pub fn run(file: &SourceFile, out: &mut Vec<Finding>) {
    let Some(rules) = ACTIVE.get().filter(|rules| !rules.is_empty()) else {
        return;
    };
    let compiled = compiled(rules);
    let path = super::shown(&file.path);
    let wanted: Vec<&Compiled> = compiled.iter().filter(|rule| applies(rule, &path)).collect();
    if wanted.is_empty() {
        return;
    }
    let tree = RustTree::shared(file);
    let subject = Subject {
        tree: &tree,
        text: &file.text,
        path: &file.path,
    };
    subject.evaluate(wanted, out);
}

/// One parsed file as a custom rule reads it.
pub(crate) struct Subject<'a> {
    pub tree: &'a RustTree,
    pub text: &'a str,
    pub path: &'a str,
}

pub(crate) fn python(subject: &Subject, rules: &[Compiled]) -> Vec<Finding> {
    let mut out = Vec::new();
    let shown = super::shown(subject.path);
    subject.evaluate(rules.iter().filter(|r| applies(r, &shown)), &mut out);
    out
}

impl Subject<'_> {
    fn evaluate<'r>(&self, wanted: impl IntoIterator<Item = &'r Compiled>, out: &mut Vec<Finding>) {
        wanted.into_iter().for_each(|rule| self.check(rule, out));
    }

    fn check(&self, rule: &Compiled, out: &mut Vec<Finding>) {
        let eval = eval::Eval {
            rule,
            tree: self.tree,
            text: self.text,
        };
        let wanted = |kind: &str| {
            rule.kinds
                .as_ref()
                .is_none_or(|kinds| kinds.iter().any(|one| one == kind))
        };
        let reports = self
            .tree
            .nodes
            .iter()
            .enumerate()
            .filter(|(_, node)| wanted(node.kind))
            .filter_map(|(id, _)| eval.report(id as u32));
        out.extend(reports.map(|(at, message)| self.finding(&rule.id, at, message)));
    }

    fn finding(&self, rule: &str, at: u32, message: String) -> Finding {
        let reported = &self.tree.nodes[at as usize];
        let (line, column) = self.tree.place(self.text, reported.start);
        Finding {
            file: self.path.to_string(),
            line,
            column,
            rule: rule.to_string(),
            message,
            symbol: None,
            priority: None,
            arguments: None,
            end: Some(self.tree.place(self.text, reported.end)),
        }
    }
}
