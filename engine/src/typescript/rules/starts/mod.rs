//! Work a call leaves running: the promises a function drops and the callbacks it hands to something that does
//! not wait for them, itself or through the project functions it calls. A function that returns or passes on a
//! promise leaves that promise to whoever holds it. A start is left out when it cannot be shown to happen: a
//! dropped thenable that only runs when `then` is called, a library declared callback, a call only a `catch`
//! reaches, a function that is declared and not run.
mod calls;
mod held;
mod listeners;
mod runners;
mod summaries;

use crate::typescript::rules::Context;
use crate::typescript::rules::effects::callees::test_sources::TestSources;
use crate::typescript::rules::effects::describe_path;
use crate::typescript::rules::effects::views::At;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::tables::kind as k;
use std::rc::Rc;
pub use summaries::State;

/// The development rule whose findings are the starts; it runs only when `--rules` names it.
pub const RULE: &str = "_LeftoverWork";
const SETTING: &str = "_LeftoverWork.tests";

/// One piece of work that is started and not waited for.
#[derive(Clone, Debug, PartialEq)]
pub struct Start {
    /// `promise` (nothing holds it), `callback` (a runner ignores the callback's promise), `timer` or `listener`.
    pub via: &'static str,
    /// Whether the handle is kept where the code may wait for it or cancel it: a field, or a timer's handle.
    pub waited: bool,
    /// The handle of the project function that runs apart; empty when the code does not show which.
    pub task: String,
    /// The handle of the call that starts it.
    pub site: String,
    /// The calls from the one asked about down to the start.
    pub path: Vec<String>,
}

fn with_store<R>(
    types: &mut Types,
    tests: Option<&Rc<TestSources>>,
    ask: impl FnOnce(&mut State, &mut Types) -> R,
) -> R {
    let mut state: State = types.take_store();
    state.tests_from(tests);
    let found = ask(&mut state, types);
    if types.refused.is_none() {
        types.put_store(state);
    }
    found
}

#[allow(dead_code, reason = "the rules that read this fact come next")]
/// What may still run when the function returns. `tests` is the run's listing of test sources, whose classes are
/// not taken as implementations.
pub fn left_running(types: &mut Types, tests: Option<&Rc<TestSources>>, function: &At) -> Rc<Vec<Start>> {
    with_store(types, tests, |state, types| state.function(types, function))
}

/// What a call or `new` expression leaves running.
pub fn at(types: &mut Types, tests: Option<&Rc<TestSources>>, call: &At) -> Vec<Start> {
    with_store(types, tests, |state, types| state.call(types, call))
}

fn message(start: &Start) -> String {
    let waited = if start.waited { " and keeps a handle on it" } else { "" };
    format!(
        "Leaves work running ({}){waited}: {}.",
        start.via,
        describe_path(&start.path)
    )
}

pub fn check(context: &mut Context) {
    let (Some((view, _)), Some(types)) = (context.estree, context.types) else {
        return;
    };
    let listing = context.setting(SETTING).and_then(TestSources::read).map(Rc::new);
    let mut found = Vec::new();
    for node in view
        .nodes()
        .filter(|node| matches!(node.kind(), "CallExpression" | "NewExpression"))
    {
        let mut types = types.borrow_mut();
        let kind = if node.is("CallExpression") {
            k::CALL_EXPRESSION
        } else {
            k::NEW_EXPRESSION
        };
        let call = types
            .handle_at(Some(kind), node.start(), node.end())
            .and_then(|handle| At::of(&mut types, &handle));
        let Some(call) = call else { continue };
        let starts = at(&mut types, listing.as_ref(), &call);
        if types.refused.is_some() {
            return;
        }
        found.extend(starts.iter().map(|start| (node.start(), node.end(), message(start))));
    }
    for (start, end, text) in found {
        context.report_range(RULE, start, Some(end), text);
    }
}
