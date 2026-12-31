//! DE_MIGHT_IGNORE: a `catch` whose handler does nothing. SpotBugs reads the last range of the exception table the
//! `catch` covers (the code of the `try` after its last `return`), which must hold no jump but those of `null` tests
//! and loops (`range.rs`), and the instruction after the handler, which must be where the code before the handler
//! jumps to as well (`follow.rs`). It is silent on `RuntimeException`, `Error`, their subclasses, `Throwable`,
//! `InterruptedException` and `CloneNotSupportedException`, and on a type whose class it has not got. The priority
//! starts at 3, one less for `Exception` itself and one less when the range has 5 bytes or more (less than 4 is never
//! reported); two more when the next line of code is not the line of the `catch` or the one after it, but one less of
//! those for `Exception` and more than 30 bytes; and two more in a handler that the code before it jumps past. Reported
//! at priority 2 or less, once per method and exception.
mod follow;
mod range;

use super::super::assign::reach;
use super::super::classes::lines::statement_start;
use super::super::folds::fixed;
use super::super::{Context, place};
use super::EXCEPTION;
use crate::engine::source::{ancestor, children, named_children, parent, walk};
use follow::Next;
use std::collections::HashSet;
use tree_sitter::Node;

pub const PATTERN: &str = "DE_MIGHT_IGNORE";
const SILENT: &[&str] = &[
    "java.lang.RuntimeException",
    "java.lang.Error",
    "java.lang.InterruptedException",
    "java.lang.CloneNotSupportedException",
];

fn part<'t>(node: Node<'t>, kind: &str) -> Option<Node<'t>> {
    children(node).into_iter().find(|part| part.kind() == kind)
}

/// The names of the types a `catch` takes that SpotBugs reports.
fn caught(context: &Context, clause: Node) -> Vec<String> {
    let index = context.resolver.index;
    part(clause, "catch_formal_parameter")
        .and_then(|parameter| part(parameter, "catch_type"))
        .map(named_children)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|kind| context.resolver.type_node(kind))
        .map(|kind| kind.erased().name())
        .filter(|name| {
            let above = index.lineage_seen(name);
            name != "java.lang.Throwable"
                && index.get_seen(name).is_some()
                && !above.iter().any(|above| SILENT[..2].contains(&above.as_str()))
                && !SILENT.contains(&name.as_str())
        })
        .collect()
}

/// Whether a statement is an `assert` javac folds away.
fn holds(context: &Context, statement: Node) -> bool {
    statement.kind() == "assert_statement" && fixed(context, statement.named_child(0)) == Some(true)
}

/// The statements of a handler that make code.
fn handled<'t>(context: &Context, clause: Node<'t>) -> Vec<Node<'t>> {
    let body = clause.child_by_field_name("body");
    body.map(named_children)
        .unwrap_or_default()
        .into_iter()
        .filter(|part| statement_start(context, *part).is_some() && !holds(context, *part))
        .collect()
}

/// Whether the method's code between the handler and its end is a `finally` or the end of a `synchronized` block.
fn unwinds(clause: Node) -> bool {
    let mut around = parent(clause);
    while let Some(node) = around {
        match node.kind() {
            "synchronized_statement" | "try_with_resources_statement" => return true,
            "try_statement" if follow::finally(node).is_some() => return true,
            "method_declaration" | "constructor_declaration" | "lambda_expression" | "class_body" => return false,
            _ => around = parent(node),
        }
    }
    false
}

/// The handler of a `catch` or the `finally` a statement is in.
fn handler(statement: Node) -> Option<Node> {
    let around = ancestor(
        statement,
        &["catch_clause", "finally_clause", "lambda_expression", "class_body"],
    );
    around.filter(|around| around.kind().ends_with("clause"))
}

/// Whether a statement is in a handler, and the code of the `try` before the handler jumps past it.
fn passed(context: &Context, statement: Node) -> bool {
    std::iter::successors(handler(statement), |around| handler(*around))
        .filter(|around| around.kind() == "catch_clause")
        .any(|clause| {
            let Some(tried) = parent(clause) else { return false };
            let earlier = follow::clauses(tried)
                .into_iter()
                .take_while(|other| other.id() != clause.id())
                .filter_map(|other| other.child_by_field_name("body"));
            let mut before = tried.child_by_field_name("body").into_iter().chain(earlier);
            follow::finally(tried).is_some() || before.any(|block| reach::completes(context, block))
        })
}

/// The line of the jump javac writes after a handler: none that counts as next to the `catch` when the jump at the end
/// of the `try` is on that line too, unless it is the line of the `catch`.
fn jumped(context: &Context, tried: Node, clause: Node, own: usize) -> Option<usize> {
    let shared = own == follow::closing(context, tried) && own != context.line(clause);
    Some(if shared { 0 } else { own })
}

/// The lines of the code that follows the handler, one for each method that has its code: no line when there is no
/// code. Nothing when the handler does something or the code before it goes on elsewhere.
fn goes_on(context: &Context, tried: Node, clause: Node, labels: usize) -> Option<Vec<Option<usize>>> {
    let clauses: Vec<Node> = follow::clauses(tried);
    let at = clauses.iter().position(|other| other.id() == clause.id())?;
    let before = match at {
        0 => tried.child_by_field_name("body"),
        _ => clauses[at - 1].child_by_field_name("body"),
    };
    let joins = before.is_none_or(|before| reach::completes(context, before));
    let after = match clauses.get(at + 1) {
        Some(next) => Some(context.line(*next)),
        None => follow::next(context, tried).line(),
    };
    let line = match handled(context, clause)[..] {
        [] if at + 1 < clauses.len() => {
            joins.then_some(jumped(context, tried, clause, follow::closing(context, tried)))
        }
        [] => match follow::next(context, tried) {
            Next::Constructs if joins => {
                let lines = place::constructors(tried);
                let lines = lines.into_iter().map(|own| follow::constructor_line(context, own));
                return Some(if labels == lines.len() {
                    lines.collect()
                } else {
                    vec![None; labels]
                });
            }
            Next::Returns(line) => Some(Some(line)),
            Next::Lands(line) => joins.then_some(Some(line)),
            Next::Jumps {
                own: Some(own),
                after: Some(after),
            } if own == after => joins.then_some(jumped(context, tried, clause, own)),
            Next::Jumps { own, after } => joins.then_some(after.or(own)),
            Next::Gives(line) => (joins && handler(tried).is_some()).then_some(Some(line)),
            Next::Constructs => None,
        },
        [only] if only.named_child_count() == 0 => match only.kind() {
            "return_statement" => (!unwinds(clause)).then_some(after),
            "continue_statement" => (joins && follow::ends_loop(context, tried)).then_some(after),
            "break_statement" => (joins && follow::ends_switch(context, tried)).then_some(after),
            _ => None,
        },
        _ => None,
    };
    line.map(|line| vec![line; labels])
}

/// Whether a `catch` is in a constructor, whose code follows that of the initializers.
fn constructs(clause: Node) -> bool {
    ancestor(clause, &["constructor_declaration", "class_body"]).is_some_and(|holder| holder.kind() != "class_body")
}

struct Found<'t> {
    priority: u8,
    clause: Node<'t>,
    message: String,
    label: String,
}

/// The findings of one file, in the order of the exception tables. The first finding of a method for an exception
/// stays unless a later one has priority 1, or is on the same line and more severe; a `catch` of priority 4 or 5 hides
/// those after it in the method.
#[derive(Default)]
struct Findings<'t> {
    found: Vec<Found<'t>>,
    stopped: HashSet<String>,
}

impl<'t> Findings<'t> {
    fn add(&mut self, new: Found<'t>) {
        if self.stopped.contains(&new.label) {
            return;
        }
        if new.priority > 3 {
            self.stopped.insert(new.label);
            return;
        }
        match self.found.iter_mut().find(|old| old.message == new.message) {
            Some(old)
                if new.priority == 1
                    || (new.priority < old.priority
                        && new.clause.start_position().row == old.clause.start_position().row) =>
            {
                *old = new;
            }
            Some(_) => {}
            None => self.found.push(new),
        }
    }
}

pub fn ignored(context: &Context) {
    if !context.wants(&[PATTERN]) {
        return;
    }
    let mut clauses = Vec::new();
    walk(context.file.tree.root_node(), |clause| {
        if clause.kind() == "catch_clause" {
            clauses.push(clause);
        }
    });
    clauses.sort_by_key(|clause| (constructs(*clause), clause.start_byte()));
    let mut findings = Findings::default();
    for clause in clauses {
        let Some(tried) = parent(clause).filter(|tried| tried.kind() != "ERROR") else {
            continue;
        };
        let types = caught(context, clause);
        if types.is_empty() || follow::finally(tried).is_some() {
            continue;
        }
        let labels = place::methods(context, clause);
        let Some(lines) = goes_on(context, tried, clause, labels.len()) else {
            continue;
        };
        let Some(bytes) = range::last(context, tried).filter(|bytes| *bytes >= 4) else {
            continue;
        };
        let line = context.line(clause);
        let passed = 2 * u8::from(passed(context, tried));
        for (label, after) in labels.iter().zip(lines) {
            let far = after.is_some_and(|after| after != line && after != line + 1);
            for kind in &types {
                findings.add(Found {
                    priority: 3 + passed + 2 * u8::from(far)
                        - u8::from(kind == EXCEPTION)
                        - u8::from(bytes >= 5)
                        - u8::from(far && kind == EXCEPTION && bytes > 30),
                    clause,
                    message: format!("{label} might ignore {kind}"),
                    label: label.clone(),
                });
            }
        }
    }
    for found in findings.found.into_iter().filter(|found| found.priority < 3) {
        let line = context.line(found.clause);
        let place = place::function(&found.label);
        context.report_placed(PATTERN, found.clause, line, found.message, place, found.priority);
    }
}
