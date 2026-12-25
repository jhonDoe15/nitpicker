use super::writes::{RUNS, writes};
use crate::engine::FileRule;
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::bindings::{Binding, Bindings};
use crate::rust::rules::crates::model_of;
use crate::rust::rules::per_item::shape::deferred::skipped_file;
use crate::rust::rules::support::{View, arguments, callee, in_test, reads, receiver, report};

const ID: &str = "no-uncommitted-transaction";

const DRIVERS: &[&str] = &["sqlx", "tokio-postgres", "postgres", "deadpool-postgres", "rusqlite"];

const BEGINS: &[&str] = &["begin", "transaction", "unchecked_transaction"];

const BORROWS: &[&str] = &["as_mut", "deref_mut"];

const PASSES: &[&str] = &["unwrap", "expect", "map_err", "context", "with_context"];

pub struct UncommittedTransaction;

#[derive(Default)]
struct Uses {
    statements: Vec<u32>,
    writes: Vec<u32>,
    commits: Vec<u32>,
    let_go: bool,
}

impl FileRule for UncommittedTransaction {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        let model = model_of(file);
        if skipped_file(file) || !DRIVERS.iter().any(|driver| model.dependency(driver).is_some()) {
            return;
        }
        let view = View::of(file);
        let bindings = view.bindings();
        for binding in bindings.all() {
            let Some(begin) = begun(&view, binding) else { continue };
            if in_test(&view, begin) {
                continue;
            }
            let Some(body) = bindings.body(binding.holder) else {
                continue;
            };
            let uses = uses(&view, &bindings, binding, body.node);
            if uses.writes.is_empty() || uses.let_go {
                continue;
            }
            let name = &binding.name;
            if uses.commits.is_empty() {
                if !fails(&view, body.node) {
                    let message = format!(
                        "`{name}` writes and `commit` is never called on it: a transaction rolls back when it is \
                         dropped, so the writes are lost although the function succeeds."
                    );
                    report(&view, begin, ID, message, out);
                }
            } else if let Some(exit) = early_success(&view, &bindings, body.node, &uses) {
                let line = view.place(&view.file.text, view.nodes[exit as usize].start).0;
                let message = format!(
                    "The `return Ok` on line {line} leaves before `{name}.commit()`: the transaction rolls back when \
                     it is dropped, so the writes made before it are lost."
                );
                report(&view, begin, ID, message, out);
            }
        }
    }
}

fn begun(view: &View, binding: &Binding) -> Option<u32> {
    if view.kind(binding.holder) != "let_declaration" || view.field(binding.holder, "pattern") != Some(binding.node) {
        return None;
    }
    let mut at = view.field(binding.holder, "value")?;
    let mut run = false;
    loop {
        at = match view.kind(at) {
            "try_expression" | "await_expression" => {
                run = true;
                *view.children(at).first()?
            }
            "parenthesized_expression" => *view.children(at).first()?,
            "call_expression" if callee(view, at).is_some_and(|name| PASSES.contains(&name)) => {
                run = true;
                receiver(view, at)?
            }
            _ => break,
        };
    }
    let started = run
        && view.kind(at) == "call_expression"
        && callee(view, at).is_some_and(|name| BEGINS.contains(&name))
        && receiver(view, at).is_some()
        && arguments(view, at).is_empty();
    started.then_some(at)
}

fn uses(view: &View, bindings: &Bindings, binding: &Binding, body: u32) -> Uses {
    let mut uses = Uses::default();
    let mut used: Vec<u32> = view
        .below(body)
        .filter(|node| bindings.resolve(*node).is_some_and(|read| read.node == binding.node))
        .collect();
    used.sort_unstable();
    for node in used {
        classify(view, node, &mut uses);
    }
    uses
}

fn classify(view: &View, node: u32, uses: &mut Uses) {
    let Some(parent) = view.parent(node) else { return };
    let method_call = |field: u32| {
        view.parent(field)
            .filter(|call| view.field(*call, "function") == Some(field))
    };
    if view.kind(parent) == "field_expression" && view.field(parent, "value") == Some(node) {
        let Some(call) = method_call(parent) else {
            uses.let_go = true;
            return;
        };
        match callee(view, call).unwrap_or_default() {
            "commit" => uses.commits.push(call),
            method if BORROWS.contains(&method) => lent(view, call, uses),
            method if RUNS.contains(&method) => {
                uses.statements.push(call);
                if writes(view, call, arguments(view, call).first().copied()) {
                    uses.writes.push(call);
                }
            }
            _ => uses.let_go = true,
        }
        return;
    }
    let mut at = node;
    while let Some(outer) = view
        .parent(at)
        .filter(|outer| matches!(view.kind(*outer), "reference_expression" | "unary_expression"))
    {
        at = outer;
    }
    if at == node {
        uses.let_go = true;
    } else {
        lent(view, at, uses);
    }
}

fn lent(view: &View, node: u32, uses: &mut Uses) {
    let Some(list) = view.parent(node).filter(|list| view.kind(*list) == "arguments") else {
        return;
    };
    let Some(call) = view.parent(list) else { return };
    if callee(view, call).is_some_and(|method| RUNS.contains(&method)) {
        uses.statements.push(call);
        if writes(view, call, receiver(view, call)) {
            uses.writes.push(call);
        }
    }
}

fn fails(view: &View, body: u32) -> bool {
    let block = view.field(body, "body").unwrap_or(body);
    let Some(last) = view.children(block).last() else {
        return false;
    };
    let text = view.text(*last);
    let value = text.strip_prefix("return ").unwrap_or(text);
    let called = value.split(['(', '!']).next().unwrap_or_default();
    value.starts_with("Err(") || (value[called.len()..].starts_with('!') && called.ends_with("bail"))
}

fn early_success(view: &View, bindings: &Bindings, body: u32, uses: &Uses) -> Option<u32> {
    let start = |node: u32| view.nodes[node as usize].start;
    let commit = uses.commits.iter().map(|call| start(*call)).min()?;
    view.below(body).find(|node| {
        view.kind(*node) == "return_expression"
            && uses
                .writes
                .iter()
                .any(|call| view.nodes[*call as usize].end < start(*node) && !apart(view, *call, *node))
            && start(*node) < commit
            && bindings.body(*node).is_some_and(|around| around.node == body)
            && view
                .children(*node)
                .first()
                .is_some_and(|value| view.text(*value).starts_with("Ok("))
            && !on_purpose(view, *node, body, &uses.statements)
    })
}

fn apart(view: &View, one: u32, other: u32) -> bool {
    let holds = |outer: u32, inner: u32| {
        let (outer, inner) = (&view.nodes[outer as usize], &view.nodes[inner as usize]);
        outer.start <= inner.start && inner.end <= outer.end
    };
    let mut at = one;
    while let Some(outer) = view.parent(at) {
        if holds(outer, other) {
            return matches!(view.kind(outer), "if_expression" | "match_block");
        }
        at = outer;
    }
    false
}

fn on_purpose(view: &View, exit: u32, body: u32, statements: &[u32]) -> bool {
    let results = results(view, statements);
    let mut at = exit;
    while let Some(outer) = view.parent(at).filter(|_| at != body) {
        let condition = match view.kind(outer) {
            "if_expression" => view.field(outer, "condition"),
            "match_expression" => view.field(outer, "value"),
            "let_declaration" => view.field(outer, "value"),
            _ => None,
        };
        if condition.is_some_and(|condition| {
            let text = view.text(condition);
            condition != at && (text.contains("rows_affected") || text.contains("dry"))
                || statements
                    .iter()
                    .any(|call| view.below(condition).any(|inner| inner == *call))
                || results.iter().any(|name| reads(view, condition, name))
        }) {
            return true;
        }
        at = outer;
    }
    false
}

fn results(view: &View, statements: &[u32]) -> Vec<String> {
    let mut names = Vec::new();
    for call in statements {
        let mut at = *call;
        while let Some(outer) = view.parent(at) {
            match view.kind(outer) {
                "let_declaration" => {
                    let pattern = view.field(outer, "pattern");
                    names.extend(
                        pattern
                            .into_iter()
                            .flat_map(|pattern| crate::rust::rules::support::bound(view, pattern)),
                    );
                    break;
                }
                "block" | "expression_statement" => break,
                _ => at = outer,
            }
        }
    }
    names
}
