//! Runs the custom Java rules on one file.
use super::{Active, Compiled, Rules, Visit, applies, compiled, eval};
use crate::custom::plugin::host::{Lines, Tree};
use crate::custom::plugin::rules::Session;
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::java::pmd::tree::{PmdTree, ROOT, Value};
use crate::java::pmd::xpath::eval::Machine;
use std::cell::{OnceCell, RefCell};
use std::sync::atomic::Ordering;

/// Runs every Java custom rule that applies to the file on its PMD-shaped tree. A rule whose query cannot be
/// answered, or whose plugin stops, takes back its findings on the file and leaves one `!custom/<id>` row.
pub fn run(active: Option<&Active>, machine: &Machine, out: &mut Vec<Finding>) {
    let Some(active) = active.filter(|active| !active.rules.is_empty()) else {
        return;
    };
    let compiled = compiled(active);
    let path = crate::custom::shown_in(&machine.file.path, &active.roots);
    let checked = Checked {
        machine,
        lines: OnceCell::new(),
        selected: compiled.queries.iter().map(|_| OnceCell::new()).collect(),
        rules: &compiled,
    };
    for (index, rule) in compiled
        .rules
        .iter()
        .enumerate()
        .filter(|(_, rule)| applies(rule, &path))
    {
        let started = active.stats.as_ref().map(|_| std::time::Instant::now());
        let before = out.len();
        out.extend(checked.findings(rule).unwrap_or_else(|trouble| {
            vec![Finding {
                message: trouble,
                ..blank(machine.file, format!("!{}", rule.id))
            }]
        }));
        if let (Some(stats), Some(started)) = (&active.stats, started) {
            stats[index]
                .0
                .fetch_add(started.elapsed().as_nanos() as u64, Ordering::Relaxed);
            stats[index].1.fetch_add((out.len() - before) as u64, Ordering::Relaxed);
        }
    }
}

/// A finding of a rule on a file, not placed yet.
fn blank(file: &SourceFile, rule: String) -> Finding {
    Finding {
        file: file.path.clone(),
        line: 0,
        column: 0,
        rule,
        message: String::new(),
        symbol: None,
        priority: None,
        arguments: None,
        end: None,
    }
}

/// One file, with what its rules share: its lines for the plugins, and what each query selects.
struct Checked<'c, 'a, 't> {
    machine: &'c Machine<'a, 't>,
    lines: OnceCell<Lines>,
    selected: Vec<OnceCell<Result<Vec<u32>, String>>>,
    rules: &'c Rules,
}

impl Checked<'_, '_, '_> {
    /// The findings of a rule, or why it could not be answered on this file.
    fn findings(&self, rule: &Compiled) -> Result<Vec<Finding>, String> {
        let eval = eval::Eval {
            rule,
            machine: self.machine,
            queries: &self.rules.queries,
            selected: &self.selected,
            trouble: RefCell::default(),
        };
        let pmd = crate::custom::plugin::java::Pmd { machine: self.machine };
        let mut session = rule.plugin.as_deref().map(Session::begin);
        let mut found = Vec::new();
        for node in self.visited(rule, &eval) {
            let reports = match &mut session {
                Some(session) => {
                    let lines = self.lines.get_or_init(|| Lines::of(&self.machine.file.text));
                    plugin_reports(&eval, session, (&pmd, lines), node)
                }
                None => eval.report(node).into_iter().collect(),
            };
            found.extend(reports.into_iter().map(|(at, message)| self.finding(rule, at, message)));
        }
        let stopped = || session.and_then(|mut session| session.stopped.take());
        eval.trouble.take().or_else(stopped).map_or(Ok(found), Err)
    }

    fn visited(&self, rule: &Compiled, eval: &eval::Eval) -> Vec<u32> {
        let tree = self.machine.tree;
        match &rule.visit {
            Visit::Kinds(kinds) => {
                let named = kinds.iter().filter_map(|kind| tree.named.get(kind.as_str()));
                let mut nodes: Vec<u32> = named.flatten().copied().collect();
                nodes.sort_unstable();
                nodes
            }
            Visit::Query(query) => eval.selected(*query).unwrap_or_default(),
            Visit::Anywhere => (0..tree.nodes.len() as u32).collect(),
        }
    }

    fn finding(&self, rule: &Compiled, at: u32, message: String) -> Finding {
        let (tree, file) = (self.machine.tree, self.machine.file);
        let place = |key: &str| match tree.attribute(file, at, key) {
            Some(Value::Whole(whole)) => whole as usize,
            _ => 0,
        };
        Finding {
            line: place("BeginLine"),
            column: place("BeginColumn"),
            message,
            end: Some(node_end(tree, file, at)),
            ..blank(file, rule.id.clone())
        }
    }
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
