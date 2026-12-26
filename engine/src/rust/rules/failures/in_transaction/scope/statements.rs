use super::super::facts::{Act, Control, Lent};
use super::{File, Scope, given_to, lent, method_on};
use crate::rust::rules::per_item::graph::called;
use crate::rust::rules::per_item::shape::chain;
use crate::rust::rules::sql::{literal_of, writes};
use crate::rust::rules::support::{View, arguments, callee, receiver};

const RUNS: &[&str] = &[
    "execute",
    "execute_many",
    "execute_raw",
    "execute_unprepared",
    "batch_execute",
    "simple_query",
    "query",
    "query_one",
    "query_opt",
    "query_raw",
    "query_typed",
    "query_all",
    "prepare",
    "prepare_typed",
    "copy_in",
    "copy_out",
    "fetch",
    "fetch_all",
    "fetch_one",
    "fetch_optional",
    "fetch_many",
];
const SENDS: &[&str] = &[
    "execute",
    "execute_many",
    "fetch",
    "fetch_all",
    "fetch_one",
    "fetch_optional",
    "fetch_many",
];
const MODEL_WRITES: &[&str] = &[
    "insert",
    "update",
    "save",
    "delete",
    "exec",
    "exec_with_returning",
    "exec_without_returning",
    "save_changes",
];
const MODEL_READS: &[&str] = &[
    "one",
    "all",
    "count",
    "first",
    "load",
    "get_result",
    "get_results",
    "load_iter",
];
const BUILDS_A_WRITE: &[&str] = &[
    "insert_into",
    "replace_into",
    "insert_or_ignore_into",
    "update",
    "delete",
];
const SAVES: &[&str] = &[
    "begin",
    "transaction",
    "savepoint",
    "begin_with_config",
    "transaction_with_config",
];

#[derive(Default)]
pub struct Found {
    pub statements: Vec<(u32, Act)>,
    pub controls: Vec<(u32, Control)>,
    pub commits: Vec<u32>,
    pub is_kept_elsewhere: bool,
}

fn control_of(text: &str) -> Option<Control> {
    let text = text.trim_start().to_ascii_lowercase();
    if text.starts_with("savepoint") {
        Some(Control::Save)
    } else if text.starts_with("release") {
        Some(Control::Release)
    } else {
        text.starts_with("rollback").then_some(Control::Undo)
    }
}

fn control_named(name: &str) -> Option<Control> {
    let name = name.to_ascii_lowercase();
    if name.contains("rollback") {
        Some(Control::Undo)
    } else if !name.contains("savepoint") {
        None
    } else if name.contains("release") {
        Some(Control::Release)
    } else {
        Some(Control::Save)
    }
}

fn builds_a_write(view: &View, call: u32) -> bool {
    chain(view, call).into_iter().skip(1).any(|link| {
        view.kind(link) == "call_expression" && callee(view, link).is_some_and(|name| BUILDS_A_WRITE.contains(&name))
    })
}

fn run(view: &View, call: u32, statement: Option<u32>) -> Act {
    Act::Run {
        writes: writes(view, call, statement) || builds_a_write(view, call),
    }
}

fn on_method(view: &View, call: u32, found: &mut Found) {
    let name = callee(view, call).unwrap_or_default();
    let statement = arguments(view, call).first().copied();
    match name {
        "commit" => found.commits.push(call),
        "rollback" => found.controls.push((call, Control::Undo)),
        _ if SAVES.contains(&name) => found.statements.push((call, Act::Opaque)),
        _ if RUNS.contains(&name) => {
            match statement
                .and_then(|node| literal_of(view, node))
                .and_then(|text| control_of(&text))
            {
                Some(control) => found.controls.push((call, control)),
                None => found.statements.push((call, run(view, call, statement))),
            }
        }
        _ => found.statements.push((call, Act::Opaque)),
    }
}

fn as_argument(view: &View, call: u32, given: u32, models: bool, found: &mut Found) {
    let name = callee(view, call).unwrap_or_default();
    let list = arguments(view, call);
    let on = receiver(view, call);
    let is_only = list.len() == 1 && on.is_some();
    if is_only && SENDS.contains(&name) {
        match on
            .and_then(|node| literal_of(view, node))
            .and_then(|text| control_of(&text))
        {
            Some(control) => found.controls.push((call, control)),
            None => found.statements.push((call, run(view, call, on))),
        }
    } else if is_only && models && MODEL_WRITES.contains(&name) {
        found.statements.push((call, Act::Run { writes: true }));
    } else if is_only && models && MODEL_READS.contains(&name) {
        found.statements.push((
            call,
            Act::Run {
                writes: builds_a_write(view, call),
            },
        ));
    } else if let Some(control) = control_named(name) {
        found.controls.push((call, control));
    } else {
        let position = list.iter().position(|one| *one == given).unwrap_or_default();
        let lent = Lent {
            path: called(view, call),
            name: name.to_string(),
            position,
            count: list.len(),
        };
        found.statements.push((call, Act::Lent(lent)));
    }
}

pub fn collect(file: &File, scope: &mut Scope, models: bool) -> Found {
    let view = &file.view;
    let mut found = Found::default();
    let mut waiting: Vec<u32> = scope.names.iter().copied().collect();
    while let Some(name) = waiting.pop() {
        for read in file.reads_of(name) {
            let top = lent(view, *read);
            let alias = on_use(file, top, models, &mut found);
            waiting.extend(alias.filter(|alias| scope.names.insert(*alias)));
        }
    }
    found.statements.sort_by_key(|(call, _)| end_of(view, *call));
    found.controls.sort_by_key(|(call, _)| end_of(view, *call));
    found
}

/// Records what one use of the transaction does, and gives the other name it may bind.
fn on_use(file: &File, top: u32, models: bool, found: &mut Found) -> Option<u32> {
    let view = &file.view;
    if let Some(call) = method_on(view, top) {
        on_method(view, call, found);
        return None;
    }
    if let Some(call) = given_to(view, top) {
        as_argument(view, call, top, models, found);
        return None;
    }
    let alias = alias(file, top);
    let is_in_macro = || view.parent(top).is_none_or(|outer| view.kind(outer) == "token_tree");
    found.is_kept_elsewhere |= alias.is_none() && !is_in_macro();
    alias
}

fn end_of(view: &View, call: u32) -> usize {
    view.nodes[call as usize].end
}

fn alias(file: &File, top: u32) -> Option<u32> {
    let view = &file.view;
    let holder = view
        .parent(top)
        .filter(|outer| view.kind(*outer) == "let_declaration")?;
    file.bindings
        .all()
        .iter()
        .find(|binding| binding.holder == holder)
        .map(|binding| binding.node)
}

pub fn is_in_a_savepoint(view: &View, controls: &[(u32, Control)], call: u32) -> bool {
    let before = controls
        .iter()
        .filter(|(control, _)| end_of(view, *control) < view.nodes[call as usize].start);
    let mut open = 0usize;
    for (_, control) in before {
        match control {
            Control::Save => open += 1,
            Control::Release => open = open.saturating_sub(1),
            Control::Undo => {}
        }
    }
    open > 0
}
