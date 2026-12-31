//! Runs the rules on one file, one after the other.
use super::XPathRules;
use super::compiled::Compiled;
use crate::engine::finding::Finding;
use crate::java::pmd::coded::flow::Flow;
use crate::java::pmd::coded::usages::Usages;
use crate::java::pmd::coded::{self, Port, ctx::Ctx, suppressions};
use crate::java::pmd::suppress::Suppressions;
use crate::java::pmd::tree::Value;
use crate::java::pmd::xpath::eval::{Focus, Machine, Seen};
use crate::java::pmd::xpath::parse::Expr;
use crate::java::pmd::xpath::value::{Env, Item};
use crate::java::pmd::xpath::vouched;
use std::cell::OnceCell;
use std::collections::BTreeSet;
use std::time::Instant;

/// What a rule came to: the files it ran on, the time it took, its findings and what went wrong.
#[derive(Clone, Default)]
pub struct Ran {
    pub files: usize,
    pub nanos: u128,
    pub findings: usize,
    pub trouble: Option<String>,
}

impl Ran {
    /// Adds what the rule came to on one more file.
    pub fn add(&mut self, ran: Ran, path: &str) {
        self.files += ran.files;
        self.nanos += ran.nanos;
        self.findings += ran.findings;
        if self.trouble.is_none() {
            self.trouble = ran.trouble.map(|trouble| format!("{path}: {trouble}"));
        }
    }

    fn handed_back(reason: &str) -> Ran {
        Ran {
            trouble: Some(format!("handed back: {reason}")),
            ..Ran::default()
        }
    }
}

/// Runs each rule that covers the file. The rule that looks at what the others left unsuppressed runs last.
pub fn run(rules: &XPathRules, machine: &Machine, out: &mut Vec<Finding>) -> Vec<Ran> {
    let covering = rules.prepared.scopes.covering(&machine.file.path);
    if !covering.iter().any(|&is_covered| is_covered) {
        return vec![Ran::default(); covering.len()];
    }
    let run = FileRun {
        rules,
        machine,
        quiet: Suppressions::of(machine.file, &rules.marker),
        imports_module: crate::java::grammar::modules::any_import(machine.file),
        usages: OnceCell::new(),
        flow: OnceCell::new(),
    };
    rules.prepared.with_copies(&covering, |copies| {
        let mut all = Vec::with_capacity(covering.len());
        let mut last = None;
        for (at, is_covered) in covering.iter().copied().enumerate() {
            let rule = is_covered.then(|| copies.at(at));
            if rule.is_some_and(|rule| rule.last) {
                last = last.or(Some(at));
            }
            all.push(match rule {
                Some(rule) if !rule.last => run.rule(at, rule, out),
                _ => Ran::default(),
            });
        }
        if let Some(at) = last {
            let rule = copies.at(at);
            all[at] = timed(|| Ran {
                findings: suppressions::report(&run.ctx(rule), &run.quiet, &rule.name, out),
                ..Ran::default()
            });
        }
        all
    })
}

/// One run of a rule on a file, with its time.
fn timed(run: impl FnOnce() -> Ran) -> Ran {
    let started = Instant::now();
    let ran = run();
    Ran {
        files: 1,
        nanos: started.elapsed().as_nanos(),
        ..ran
    }
}

/// The file the rules run on, with what they share.
struct FileRun<'r, 'a, 't> {
    rules: &'r XPathRules,
    machine: &'r Machine<'a, 't>,
    quiet: Suppressions,
    imports_module: bool,
    usages: OnceCell<Usages>,
    flow: OnceCell<Flow>,
}

impl<'a, 't> FileRun<'_, 'a, 't> {
    fn rule(&self, at: usize, rule: &Compiled, out: &mut Vec<Finding>) -> Ran {
        if self.imports_module {
            self.hand_back(&rule.name, out);
            return Ran::handed_back("the file imports a module");
        }
        if let Some(reason) = &self.rules.prepared.held[at] {
            self.hand_back(&rule.name, out);
            return Ran::handed_back(reason);
        }
        timed(|| match rule.port {
            Some(port) => self.port(port, rule, out),
            None => self.query(at, rule, out),
        })
    }

    fn ctx<'c>(&'c self, rule: &'c Compiled) -> Ctx<'c, 'a, 't> {
        Ctx {
            tree: self.machine.tree,
            file: self.machine.file,
            machine: self.machine,
            properties: &rule.values,
            usages: &self.usages,
            flow: &self.flow,
        }
    }

    fn port(&self, port: Port, rule: &Compiled, out: &mut Vec<Finding>) -> Ran {
        let ctx = self.ctx(rule);
        let mut hits = Vec::new();
        port(&ctx, &mut hits);
        let mut ran = Ran::default();
        for hit in hits {
            if self.is_dropped(rule, hit.node, &mut ran.trouble) {
                continue;
            }
            let pattern = hit.message.as_deref().unwrap_or(&rule.message);
            let message = coded::expanded(&ctx, coded::formatted(pattern, &hit.args), hit.node);
            out.push(self.finding(rule, hit.node, message));
            ran.findings += 1;
        }
        self.crash_row(&rule.name, ran.trouble.as_deref(), out);
        ran
    }

    fn query(&self, at: usize, rule: &Compiled, out: &mut Vec<Finding>) -> Ran {
        let is_vouched = self.rules.prepared.is_vouched(at);
        let before = out.len();
        *self.machine.seen.borrow_mut() = (is_vouched || self.rules.recording.is_some()).then(Seen::default);
        let (ran, reported) = match &rule.query {
            Ok(query) => self.query_findings(query, rule, out),
            Err(problem) => {
                let trouble = Some(format!("not parsed: {problem}"));
                (
                    Ran {
                        trouble,
                        ..Ran::default()
                    },
                    Vec::new(),
                )
            }
        };
        let Some(seen) = self.machine.seen.borrow_mut().take() else {
            return ran;
        };
        let mut images = BTreeSet::new();
        if rule.message.contains("{0}") {
            let nodes = &self.machine.tree.nodes;
            images.extend(reported.iter().map(|id| nodes[*id as usize].name.to_string()));
        }
        // A reason drops what the rule found on this file, crash rows included, and PMD runs it instead.
        if is_vouched && let Some(reason) = vouched::outside_seen(&seen, &images) {
            out.truncate(before);
            self.hand_back(&rule.name, out);
            return Ran::handed_back(&reason);
        }
        if let Some((_, facts)) = &self.rules.recording
            && let Ok(mut facts) = facts.lock()
        {
            facts.take(&seen);
            facts.images.extend(images);
        }
        ran
    }

    /// Adds the findings of a query; returns the reported nodes too.
    fn query_findings(&self, query: &Expr, rule: &Compiled, out: &mut Vec<Finding>) -> (Ran, Vec<u32>) {
        let mut env: Env = rule.properties.clone();
        let result = self.machine.eval(query, &Focus::on(&Item::Node(0)), &mut env);
        let failure = self.machine.trouble.borrow_mut().take();
        if failure.is_some() {
            // PMD reports no findings of a rule for a file on which the query fails.
            self.crash_row(&rule.name, failure.as_deref(), out);
            let ran = Ran {
                trouble: failure,
                ..Ran::default()
            };
            return (ran, Vec::new());
        }
        let mut trouble = None;
        let mut reported = Vec::new();
        for item in result.items() {
            let Item::Node(id) = item else { continue };
            if !self.is_dropped(rule, *id, &mut trouble) {
                let image = self.machine.tree.image(*id);
                out.push(self.finding(rule, *id, formatted(&rule.message, image.as_deref())));
                reported.push(*id);
            }
        }
        self.crash_row(&rule.name, trouble.as_deref(), out);
        let ran = Ran {
            findings: reported.len(),
            trouble,
            ..Ran::default()
        };
        (ran, reported)
    }

    /// Whether a comment, an annotation or the `violationSuppressXPath` of the rule silences a finding on a node.
    fn is_dropped(&self, rule: &Compiled, node: u32, trouble: &mut Option<String>) -> bool {
        let machine = self.machine;
        if !self.quiet.idle() && self.quiet.hides(machine, node, &rule.name) {
            return true;
        }
        matches!(&rule.suppress, Some(Ok(suppress)) if dropped_by(machine, suppress, &Item::Node(node), trouble))
    }

    fn place(&self, node: u32, key: &str) -> usize {
        match self.machine.tree.attribute(self.machine.file, node, key) {
            Some(Value::Whole(whole)) => whole as usize,
            _ => 0,
        }
    }

    fn finding(&self, rule: &Compiled, node: u32, message: String) -> Finding {
        Finding {
            line: self.place(node, "BeginLine"),
            column: self.place(node, "BeginColumn"),
            ..Finding::of_file(&self.machine.file.path, rule.name.clone(), message)
        }
    }

    /// The row that tells the orchestrator a vouched rule is not answered here: PMD runs it on this file.
    fn hand_back(&self, rule: &str, out: &mut Vec<Finding>) {
        let path = &self.machine.file.path;
        out.push(Finding::of_file(path, "_HandBack".to_string(), rule.to_string()));
    }

    /// The crash row PMD's processing error becomes: one per rule and file, however many findings it dropped.
    fn crash_row(&self, rule: &str, trouble: Option<&str>, out: &mut Vec<Finding>) {
        if let Some(trouble) = trouble {
            let path = &self.machine.file.path;
            out.push(Finding::of_file(path, format!("!{rule}"), trouble.to_string()));
        }
    }
}

/// Whether `violationSuppressXPath` drops a finding on `item`. PMD drops the finding as well when the query fails
/// (it records a processing error and keeps the rule's other findings), so a failure counts as a hit here:
/// an error, or an item that is not a node (`string(...) = 'x'` is a boolean, which PMD refuses).
fn dropped_by(machine: &Machine, suppress: &Expr, item: &Item, trouble: &mut Option<String>) -> bool {
    let selected = machine.eval(suppress, &Focus::on(item), &mut Env::default());
    let failure = machine.trouble.borrow_mut().take().or_else(|| {
        selected
            .items()
            .iter()
            .any(|selected| !matches!(selected, Item::Doc | Item::Node(_) | Item::Attr(..)))
            .then(|| "XPath rule expression returned a non-node".to_string())
    });
    let dropped = failure.is_some() || !selected.items().is_empty();
    if let Some(failure) = failure {
        trouble.get_or_insert(format!("violationSuppressXPath: {failure}"));
    }
    dropped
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
