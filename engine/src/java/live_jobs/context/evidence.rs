//! What a test shows about the job it runs: that it needs the rows untouched until its own run, or changed by it.
use super::super::stores::Reach;
use super::super::switches::annotations;
use super::checks::{self, Claim};
use super::rows::store_read;
use crate::engine::source::{SourceFile, Up, ancestor, named_children, walk};
use crate::java::fields::Fields;
use crate::java::helpers::{call_name, enclosing_method};
use crate::java::types::project::JavaProject;
use regex::Regex;
use std::sync::LazyLock;
use tree_sitter::Node;

/// Text of a test method that waits until a result is there, whichever run brought it.
const WAITS: [&str; 7] = [
    "sleep(",
    "await",
    "Awaitility",
    "untilAsserted",
    "timeout(",
    "eventually",
    "waitFor",
];
const REPEATS: [&str; 4] = [
    "for_statement",
    "enhanced_for_statement",
    "while_statement",
    "do_statement",
];
const MAX_HELPERS: usize = 10;

/// An annotation that rolls the test back in a transaction of its own, or skips it.
static APART: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:Transactional|Ignore|Disabled\w*|Enabled\w*)$").expect("pattern"));
static HAS_APART: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"@(?:[\w.]+\.)?(?:Transactional|Ignore|Disabled|Enabled)").expect("pattern"));
/// The start of the calls that tests take from a library with `import static ...*`.
static IMPORTED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:assert|verify|when|given|do|any|eq|mock|times|never|fail)").expect("pattern"));
/// A call that leaves the rows as they are, between what the test expects of them and its own run.
static ONLY_READS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"^(?:(?:get|is|has|find|count|exists|map|to|any|all|none|or|assert|contains)(?:[A-Z]\w*)?|",
        r"print\w*|info|debug|warn|stream|filter|collect|size|equals|name|id|status|of)$",
    ))
    .expect("pattern")
});

/// The texts of a test method and of the class's own methods it calls; `None` when it calls one of a base class.
fn with_helpers<'f>(file: &'f SourceFile, method: Node) -> Option<Vec<&'f str>> {
    let mut methods = Vec::new();
    walk(file.tree.root_node(), |node| {
        if node.kind() == "method_declaration" {
            methods.push(node);
        }
    });
    let inherits = ancestor(method, &["class_declaration"]).is_some_and(|class| class.field("superclass").is_some());
    let mut read = vec![method];
    let mut next = 0;
    while next < read.len() && read.len() < MAX_HELPERS {
        let mut called = Vec::new();
        walk(read[next], |node| {
            if node.kind() == "method_invocation" && node.field("object").is_none_or(|object| object.kind() == "this") {
                called.push(call_name(file, node));
            }
        });
        next += 1;
        for name in called {
            let own: Vec<Node> = methods.iter().copied().filter(|own| named(file, *own, name)).collect();
            if own.is_empty() && inherits && !IMPORTED.is_match(name) && !file.text.contains(&format!(".{name};")) {
                return None;
            }
            read.extend(
                own.into_iter()
                    .filter(|own| read.iter().all(|known| known.id() != own.id()))
                    .collect::<Vec<_>>(),
            );
        }
    }
    Some(read.into_iter().map(|method| file.text_of(method)).collect())
}

fn named(file: &SourceFile, declaration: Node, name: &str) -> bool {
    declaration.field("name").is_some_and(|own| file.text_of(own) == name)
}

/// Whether the method runs apart from the timer's thread or waits for a result that either run may bring.
pub fn is_settled(project: &JavaProject, file: &SourceFile, method: Node) -> bool {
    let own = |name: &str| {
        let ending = format!(".{name}");
        let mut sources = project
            .sources
            .iter()
            .filter(|(class, _)| *class == name || class.ends_with(&ending));
        sources.any(|(_, path)| HAS_APART.is_match(&std::fs::read_to_string(path).unwrap_or_default()))
    };
    let Some(texts) = with_helpers(file, method) else {
        return true;
    };
    let waits = |text: &str| WAITS.iter().any(|mark| text.contains(mark));
    let holds = |text: &str| text.contains("TestTransaction") || text.contains(".getTransaction(");
    texts.into_iter().any(|text| waits(text) || holds(text))
        || annotations(file, method)
            .iter()
            .any(|(name, _)| APART.is_match(name) || own(name))
}

/// Whether the call runs in the test's own thread and outside of what another call wraps around it: a transaction, an
/// executor, or a loop that runs the job until it is through. An assertion that only runs a lambda changes nothing.
pub fn runs_plainly(file: &SourceFile, call: Node) -> bool {
    if ancestor(call, &REPEATS).is_some() {
        return false;
    }
    let around = std::iter::successors(call.up(), |inner| inner.up());
    let mut lambdas = around.filter(|outer| outer.kind() == "lambda_expression");
    lambdas.all(|lambda| {
        let given = lambda.up().and_then(|list| list.up());
        given.is_some_and(|outer| outer.kind() == "method_invocation" && asserts(file, outer))
    })
}

/// Whether the method declares a variable or parameter that hides the field.
pub fn hides_field(file: &SourceFile, method: Node, name: &str) -> bool {
    let mut found = false;
    walk(method, |node| {
        let declares = matches!(node.kind(), "variable_declarator" | "formal_parameter" | "resource");
        found |= declares && node.field("name").is_some_and(|own| file.text_of(own) == name);
    });
    found
}

/// What the test around a call expects of the rows the job works on.
#[derive(Default)]
pub struct Expected<'f> {
    /// It needs its own run to return some, which it does not when another run took the rows first.
    result: bool,
    /// The states it needs rows of a store to be in before its own run, with the type of the store.
    untaken: Vec<(String, &'f str)>,
    /// It needs a row to be in a finished state as soon as its own run returns.
    changed: bool,
}

impl<'f> Expected<'f> {
    pub fn of(file: &'f SourceFile, call: Node) -> Option<Expected<'f>> {
        let method = enclosing_method(call)?;
        let mut expected = Expected::default();
        let mut first: Option<Node> = None;
        walk(method, |node| {
            if !asserts(file, node) {
                return;
            }
            if node.end_byte() <= call.start_byte() {
                expected
                    .untaken
                    .extend(untaken(file, node).filter(|_| only_reads_between(file, node, call)));
                return;
            }
            expected.result |= needs_result(file, call, node);
            let after = node.start_byte() >= call.end_byte();
            if after && first.is_none_or(|first| node.start_byte() < first.start_byte()) {
                first = Some(node);
            }
        });
        expected.changed = first.is_some_and(|node| needs_finished(file, call, node));
        Some(expected)
    }

    /// Whether there is anything a timer could break.
    pub fn is_empty(&self) -> bool {
        !self.result && !self.changed && self.untaken.is_empty()
    }

    /// Whether a run of the timer's makes the test fail.
    pub fn breaks_with(&self, job: &Reach) -> bool {
        let takes_state = self.untaken.iter().any(|(store, state)| job.takes_from(store, state));
        job.takes_rows() && (self.result || takes_state || (self.changed && job.passes_over()))
    }
}

/// The store and the state it expects its rows to be in, read from the store by the test: `PENDING`.
fn untaken<'f>(file: &'f SourceFile, assertion: Node) -> Option<(String, &'f str)> {
    let check = checks::read(file, assertion)?;
    let read = store_read(file, check.subject)?;
    let state = match check.claim {
        Claim::State(state) => Some(state),
        Claim::Some => {
            let given = read.call.field("arguments").map(named_children).unwrap_or_default();
            given.into_iter().find_map(|value| checks::state(file, value))
        }
    };
    state
        .filter(|state| checks::is_untaken(state))
        .map(|state| (read.store, state))
}

/// Whether nothing between an assertion and the run may make rows due that were not before.
fn only_reads_between(file: &SourceFile, assertion: Node, call: Node) -> bool {
    let Some(method) = enclosing_method(call) else {
        return false;
    };
    let mut reads = true;
    walk(method, |node| {
        let between = node.start_byte() >= assertion.end_byte() && node.end_byte() <= call.start_byte();
        let checks = || std::iter::successors(node.up(), |inner| inner.up()).any(|outer| asserts(file, outer));
        if between && node.kind() == "method_invocation" {
            reads &= is_verb_of_assertion(file, node) || ONLY_READS.is_match(call_name(file, node)) || checks();
        }
    });
    reads
}

/// `isEqualTo` in `assertThat(status).isEqualTo("PENDING")`.
fn is_verb_of_assertion(file: &SourceFile, call: Node) -> bool {
    std::iter::successors(call.field("object"), |inner| inner.field("object")).any(|inner| asserts(file, inner))
}

/// Whether the assertion needs some rows from the call itself, directly or through its variable.
fn needs_result(file: &SourceFile, call: Node, assertion: Node) -> bool {
    let Some(check) = checks::read(file, assertion).filter(|check| matches!(check.claim, Claim::Some)) else {
        return false;
    };
    let sized = call_name(file, check.subject) == "size";
    let subject = check.subject.field("object").filter(|_| sized).unwrap_or(check.subject);
    let stored = || stored_in(file, call).is_some_and(|name| file.text_of(subject) == name);
    subject.id() == call.id() || subject.kind() == "identifier" && stored()
}

/// Whether the assertion needs a finished state in a row read after the call, a state the test did not write itself.
fn needs_finished(file: &SourceFile, call: Node, assertion: Node) -> bool {
    let Some(check) = checks::read(file, assertion) else {
        return false;
    };
    let Claim::State(state) = check.claim else { return false };
    let body = enclosing_method(call).and_then(|method| method.field("body"));
    let before = body.map_or("", |body| &file.text[body.start_byte()..call.start_byte()]);
    let fresh = store_read(file, check.subject).is_some_and(|read| read.call.start_byte() >= call.end_byte());
    checks::is_finished(state) && fresh && !before.to_uppercase().contains(state)
}

fn asserts(file: &SourceFile, node: Node) -> bool {
    node.kind() == "method_invocation" && call_name(file, node).starts_with("assert")
}

/// The variable a call's value is stored in.
fn stored_in<'f>(file: &'f SourceFile, call: Node) -> Option<&'f str> {
    let declarator = call.up().filter(|outer| outer.kind() == "variable_declarator")?;
    declarator.field("name").map(|name| file.text_of(name))
}
