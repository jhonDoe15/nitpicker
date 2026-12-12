//! `no-shrinking-worklist-join` (#2147): a work-list loop that queues a successor when its stored state changed,
//! where the stored state is replaced by one predecessor's output, or joined while the transfer removes facts it
//! holds. The loop stops on "nothing changed", so a later, smaller contribution can overwrite a larger one.
use crate::engine::finding::Finding;
use crate::engine::source::{SourceFile, named_children, parent, walk};
use crate::rust::rules::support::{arguments, bound, callee, calls, collection, in_test, origin, Origin, reads, receiver, report};
use tree_sitter::Node;

pub const ID: &str = "no-shrinking-worklist-join";
const POPS: &[&str] = &["pop", "pop_front", "pop_back", "pop_first", "pop_last"];
const PUSHES: &[&str] = &["push", "push_back", "push_front", "insert"];
const JOINS: &[&str] = &["join", "merge", "union", "meet", "widen"];
const COPIES: &[&str] = &["clone", "cloned", "to_owned", "to_vec"];
const REMOVES: &[&str] = &["remove", "remove_entry", "swap_remove", "take"];

pub struct ShrinkingWorklistJoin;

struct Worklist<'t> {
    body: Node<'t>,
    list: String,
    node: Vec<String>,
}

fn worklist<'t>(file: &SourceFile, loop_node: Node<'t>) -> Option<Worklist<'t>> {
    let condition = loop_node.child_by_field_name("condition").filter(|condition| condition.kind() == "let_condition")?;
    let pop = condition.child_by_field_name("value").filter(|value| value.kind() == "call_expression" && callee(file, *value).is_some_and(|name| POPS.contains(&name)))?;
    let list = collection(file, receiver(pop)?).to_string();
    Some(Worklist { body: loop_node.child_by_field_name("body")?, list, node: bound(file, condition.child_by_field_name("pattern")?) })
}

fn first_name<'f>(file: &'f SourceFile, node: Node) -> Option<&'f str> {
    let mut found = None;
    walk(node, |inner| {
        if found.is_none() && matches!(inner.kind(), "identifier" | "self") {
            found = Some(file.text_of(inner));
        }
    });
    found
}

/// Whether a condition asks if the stored state changed: a `!=` with a side that reads the state. Ordered tests (a
/// min or max update), first visits (`!visited[s]`, `is_none()`, `!contains_key`) and sentinels are not that.
fn changed(file: &SourceFile, condition: Node, state: &str) -> bool {
    let mut found = false;
    walk(condition, |node| {
        let unequal = node.kind() == "binary_expression" && node.child_by_field_name("operator").is_some_and(|operator| file.text_of(operator) == "!=");
        found |= unequal && reads(file, node, state);
    });
    found
}

/// Whether a value reads the stored state, directly or through a `let` that reads the state at the same key.
fn reads_state(file: &SourceFile, value: Node, state: &str, key: &str) -> bool {
    if reads(file, value, state) {
        return true;
    }
    let mut through = false;
    walk(value, |node| {
        if node.kind() == "identifier" {
            through |= matches!(origin(file, node, file.text_of(node)), Origin::Value(source) if reads(file, source, state) && reads(file, source, key));
        }
    });
    through
}

/// A store of a successor's state that does not read the stored value: `state.insert(next, out)`,
/// `state[next] = out`, keyed by something other than the popped node, with the state's name.
fn replacing_store<'t, 'f>(file: &'f SourceFile, scope: Node<'t>, work: &Worklist) -> Option<(Node<'t>, &'f str)> {
    let mut found = None;
    walk(scope, |node| {
        let (state, key, value) = match node.kind() {
            "call_expression" if callee(file, node) == Some("insert") => {
                let given = arguments(node);
                (receiver(node), given.first().copied(), given.get(1).copied())
            }
            "assignment_expression" => {
                let left = node.child_by_field_name("left");
                let index = left.filter(|left| left.kind() == "index_expression").map(named_children).unwrap_or_default();
                (index.first().copied(), index.get(1).copied(), node.child_by_field_name("right"))
            }
            _ => (None, None, None),
        };
        let (Some(state), Some(key), Some(value)) = (state, key, value) else { return };
        let Some(name) = first_name(file, state) else { return };
        let popped = work.node.iter().any(|node_name| reads(file, key, node_name));
        let key_name = first_name(file, key).unwrap_or_default();
        if found.is_none() && name != work.list && !popped && !reads_state(file, value, name, key_name) {
            found = Some((node, name));
        }
    });
    found
}

/// Whether the loop body removes facts from a copy of the state depending on the facts it holds.
fn kills(file: &SourceFile, body: Node, state: &str) -> bool {
    let mut copies = Vec::new();
    walk(body, |node| {
        if node.kind() != "let_declaration" {
            return;
        }
        let (Some(pattern), Some(value)) = (node.child_by_field_name("pattern"), node.child_by_field_name("value")) else { return };
        let copied = calls(value).into_iter().any(|call| callee(file, call).is_some_and(|name| COPIES.contains(&name)));
        if copied && reads(file, value, state) {
            copies.extend(bound(file, pattern));
        }
    });
    calls(body).into_iter().any(|call| {
        let Some(on) = receiver(call).filter(|on| on.kind() == "identifier" && copies.iter().any(|copy| copy == file.text_of(*on))) else { return false };
        let copy = file.text_of(on);
        let given = arguments(call);
        let depends = |argument: &Node| {
            reads(file, *argument, copy) || reads(file, *argument, state) || argument.kind() == "identifier" && matches!(origin(file, *argument, file.text_of(*argument)), Origin::Value(value) if reads(file, value, copy) || reads(file, value, state))
        };
        match callee(file, call).unwrap_or_default() {
            "clear" => true,
            "retain" | "retain_mut" => given.iter().any(|test| test.child_by_field_name("body").is_some_and(|body| reads(file, body, copy) || reads(file, body, state))),
            name if REMOVES.contains(&name) => given.iter().any(depends),
            _ => false,
        }
    })
}

fn check_push(file: &SourceFile, work: &Worklist, push: Node, out: &mut Vec<Finding>) {
    let mut at = parent(push);
    while let Some(node) = at.filter(|node| node.id() != work.body.id()) {
        if node.kind() == "if_expression" {
            let condition = node.child_by_field_name("condition");
            if let Some(join) = condition.and_then(|condition| calls(condition).into_iter().find(|call| callee(file, *call).is_some_and(|name| JOINS.contains(&name)))) {
                let state = receiver(join).and_then(|on| first_name(file, on)).unwrap_or_default();
                if kills(file, work.body, state) {
                    let message = format!("`{}` joins into the stored state, but the transfer removes facts from a copy of that state depending on what it holds, and a join cannot take back what an earlier pass sent: keep the last output per edge and recompute the input from all of them.", file.text_of(join));
                    report(file, join, ID, message, out);
                }
                return;
            }
            let store = replacing_store(file, node, work).filter(|(_, state)| condition.is_some_and(|condition| changed(file, condition, state)));
            if let Some((store, _)) = store {
                let message = format!("`{}` replaces the stored state of a successor with this node's output, and the loop queues it again only when that changed, so a later, smaller contribution overwrites a larger one from another predecessor: join it with the stored state.", file.text_of(store));
                report(file, store, ID, message, out);
                return;
            }
        }
        at = parent(node);
    }
}

impl crate::engine::FileRule for ShrinkingWorklistJoin {
    fn id(&self) -> &'static str {
        ID
    }
    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        let mut loops = Vec::new();
        walk(file.tree.root_node(), |node| {
            if node.kind() == "while_expression" && !in_test(file, node) {
                if let Some(found) = worklist(file, node) {
                    loops.push(found);
                }
            }
        });
        let mut seen = std::collections::HashSet::new();
        for work in loops {
            let pushes: Vec<Node> = calls(work.body).into_iter().filter(|call| callee(file, *call).is_some_and(|name| PUSHES.contains(&name)) && receiver(*call).is_some_and(|on| collection(file, on) == work.list)).collect();
            let mut found = Vec::new();
            for push in pushes {
                check_push(file, &work, push, &mut found);
            }
            out.extend(found.into_iter().filter(|finding| seen.insert((finding.line, finding.column))));
        }
    }
}
