//! `no-shrinking-worklist-join` (#2147): a work-list loop that queues a successor when its stored state changed,
//! where the stored state is replaced by one predecessor's output, or joined while the transfer removes facts it
//! holds. The loop stops on "nothing changed", so a later, smaller contribution can overwrite a larger one.
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::rules::support::{
    Origin, View, arguments, bound, callee, calls, collection, in_test, origin, reads, receiver, report,
};

pub const ID: &str = "no-shrinking-worklist-join";
const POPS: &[&str] = &["pop", "pop_front", "pop_back", "pop_first", "pop_last"];
const PUSHES: &[&str] = &["push", "push_back", "push_front", "insert"];
const JOINS: &[&str] = &["join", "merge", "union", "meet", "widen"];
const COPIES: &[&str] = &["clone", "cloned", "to_owned", "to_vec"];
const REMOVES: &[&str] = &["remove", "remove_entry", "swap_remove", "take"];

pub struct ShrinkingWorklistJoin;

struct Worklist {
    body: u32,
    list: String,
    node: Vec<String>,
}

fn worklist(view: &View, loop_node: u32) -> Option<Worklist> {
    let condition = view
        .field(loop_node, "condition")
        .filter(|condition| view.kind(*condition) == "let_condition")?;
    let pop = view.field(condition, "value").filter(|value| {
        view.kind(*value) == "call_expression" && callee(view, *value).is_some_and(|name| POPS.contains(&name))
    })?;
    let list = collection(view, receiver(view, pop)?).to_string();
    Some(Worklist {
        body: view.field(loop_node, "body")?,
        list,
        node: bound(view, view.field(condition, "pattern")?),
    })
}

fn first_name<'f>(view: &View<'f>, node: u32) -> Option<&'f str> {
    view.below(node)
        .find(|inner| matches!(view.kind(*inner), "identifier" | "self"))
        .map(|inner| view.text(inner))
}

/// Whether a condition asks if the stored state changed: a `!=` with a side that reads the state. Ordered tests (a
/// min or max update), first visits (`!visited[s]`, `is_none()`, `!contains_key`) and sentinels are not that.
fn changed(view: &View, condition: u32, state: &str) -> bool {
    view.below(condition)
        .any(|node| view.kind(node) == "binary_expression" && view.marks(node) == "!=" && reads(view, node, state))
}

/// Whether a value reads the stored state, directly or through a `let` that reads the state at the same key.
fn reads_state(view: &View, value: u32, state: &str, key: &str) -> bool {
    let through = |node: u32| {
        view.kind(node) == "identifier"
            && matches!(
                origin(view, node, view.text(node)),
                Origin::Value(source) if reads(view, source, state) && reads(view, source, key)
            )
    };
    reads(view, value, state) || view.below(value).any(through)
}

/// A store of a successor's state that does not read the stored value: `state.insert(next, out)`,
/// `state[next] = out`, keyed by something other than the popped node, with the state's name.
fn replacing_store<'f>(view: &View<'f>, scope: u32, work: &Worklist) -> Option<(u32, &'f str)> {
    for node in view.below(scope) {
        let (state, key, value) = match view.kind(node) {
            "call_expression" if callee(view, node) == Some("insert") => {
                let given = arguments(view, node);
                (receiver(view, node), given.first().copied(), given.get(1).copied())
            }
            "assignment_expression" => {
                let left = view
                    .field(node, "left")
                    .filter(|left| view.kind(*left) == "index_expression");
                let index = left.map_or_default(|left| view.children(left));
                (index.first().copied(), index.get(1).copied(), view.field(node, "right"))
            }
            _ => (None, None, None),
        };
        let (Some(state), Some(key), Some(value)) = (state, key, value) else {
            continue;
        };
        let Some(name) = first_name(view, state) else { continue };
        let popped = work.node.iter().any(|node_name| reads(view, key, node_name));
        let key_name = first_name(view, key).unwrap_or_default();
        if name != work.list && !popped && !reads_state(view, value, name, key_name) {
            return Some((node, name));
        }
    }
    None
}

/// Whether the loop body removes facts from a copy of the state depending on the facts it holds.
fn kills(view: &View, body: u32, state: &str) -> bool {
    let mut copies = Vec::new();
    for node in view.below(body).filter(|node| view.kind(*node) == "let_declaration") {
        let (Some(pattern), Some(value)) = (view.field(node, "pattern"), view.field(node, "value")) else {
            continue;
        };
        let copied = calls(view, value)
            .into_iter()
            .any(|call| callee(view, call).is_some_and(|name| COPIES.contains(&name)));
        if copied && reads(view, value, state) {
            copies.extend(bound(view, pattern));
        }
    }
    calls(view, body).into_iter().any(|call| {
        let Some(on) = receiver(view, call)
            .filter(|on| view.kind(*on) == "identifier" && copies.iter().any(|copy| copy == view.text(*on)))
        else {
            return false;
        };
        let copy = view.text(on);
        let given = arguments(view, call);
        let depends = |argument: &u32| {
            let argument = *argument;
            reads(view, argument, copy)
                || reads(view, argument, state)
                || view.kind(argument) == "identifier"
                    && matches!(
                        origin(view, argument, view.text(argument)),
                        Origin::Value(value) if reads(view, value, copy) || reads(view, value, state)
                    )
        };
        match callee(view, call).unwrap_or_default() {
            "clear" => true,
            "retain" | "retain_mut" => given.iter().any(|test| {
                view.field(*test, "body")
                    .is_some_and(|body| reads(view, body, copy) || reads(view, body, state))
            }),
            name if REMOVES.contains(&name) => given.iter().any(depends),
            _ => false,
        }
    })
}

fn check_push(view: &View, work: &Worklist, push: u32, out: &mut Vec<Finding>) {
    let up = std::iter::successors(view.parent(push), |node| view.parent(*node));
    let guards = up
        .take_while(|node| *node != work.body)
        .filter(|node| view.kind(*node) == "if_expression");
    for guard in guards {
        let condition = view.field(guard, "condition");
        if let Some(join) = condition.and_then(|condition| joining(view, condition)) {
            check_join(view, work, join, out);
            return;
        }
        let store = replacing_store(view, guard, work)
            .filter(|(_, state)| condition.is_some_and(|condition| changed(view, condition, state)));
        if let Some((store, _)) = store {
            let message = format!(
                "`{}` replaces the stored state of a successor with this node's output, and the loop queues it again \
                 only when that changed, so a later, smaller contribution overwrites a larger one from another \
                 predecessor: join it with the stored state.",
                view.text(store)
            );
            report(view, store, ID, message, out);
            return;
        }
    }
}

fn joining(view: &View, condition: u32) -> Option<u32> {
    let mut calls = calls(view, condition).into_iter();
    calls.find(|call| callee(view, *call).is_some_and(|name| JOINS.contains(&name)))
}

/// Reports a join into the stored state when the transfer takes facts out of a copy of that state.
fn check_join(view: &View, work: &Worklist, join: u32, out: &mut Vec<Finding>) {
    let state = receiver(view, join).and_then(|on| first_name(view, on));
    if kills(view, work.body, state.unwrap_or_default()) {
        let message = format!(
            "`{}` joins into the stored state, but the transfer removes facts from a copy of that state depending on \
             what it holds, and a join cannot take back what an earlier pass sent: keep the last output per edge and \
             recompute the input from all of them.",
            view.text(join)
        );
        report(view, join, ID, message, out);
    }
}

impl crate::engine::FileRule for ShrinkingWorklistJoin {
    fn id(&self) -> &'static str {
        ID
    }
    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        let view = View::of(file);
        let loops: Vec<Worklist> = view
            .all()
            .filter(|node| view.kind(*node) == "while_expression" && !in_test(&view, *node))
            .filter_map(|node| worklist(&view, node))
            .collect();
        let mut seen = std::collections::HashSet::new();
        for work in loops {
            let queued = |call: &u32| {
                callee(&view, *call).is_some_and(|name| PUSHES.contains(&name))
                    && receiver(&view, *call).is_some_and(|on| collection(&view, on) == work.list)
            };
            let pushes: Vec<u32> = calls(&view, work.body).into_iter().filter(queued).collect();
            let mut found = Vec::new();
            for push in pushes {
                check_push(&view, &work, push, &mut found);
            }
            out.extend(
                found
                    .into_iter()
                    .filter(|finding| seen.insert((finding.line, finding.column))),
            );
        }
    }
}
