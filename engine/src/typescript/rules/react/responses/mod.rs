//! `react-no-out-of-order-response`: a request started on each change of a field whose answer is shown without
//! asking whether it is still the newest one.
mod flow;
mod requests;
mod runs;
mod staleness;

use super::effects::argument;
use super::state::setter_pair;
use super::{is_function, name_of, own_nodes};
use crate::typescript::rules::Context;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use flow::{Run, Values, bindings_in, grown, mentions, mentions_outside_awaits};
use requests::{is_handled_elsewhere, reader_of};
use runs::{function_behind, is_locked, runs_of, text_handler};
use staleness::{is_held_back, leaves, may_have_changed, test_of};

const RULE: &str = "react-no-out-of-order-response";
const STATUS: [&str; 3] = ["ok", "status", "headers"];
const EQUALITY: [&str; 4] = ["===", "!==", "==", "!="];
const MEMBER_PARTS: [&str; 3] = ["MemberExpression", "ChainExpression", "TSNonNullExpression"];

struct Late<'s> {
    setter: Node<'s>,
    reader: String,
}

fn in_catch(node: Node) -> bool {
    node.ancestors()
        .take_while(|each| !is_function(*each))
        .any(|each| each.is("CatchClause"))
}

/// The value a call hands to a `useState` setter, when it is no updater.
fn state_value<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> Option<Node<'s>> {
    let callee = node.node("callee").filter(|_| node.is("CallExpression"))?;
    setter_pair(scopes, callee).filter(|pair| pair.hook == "useState")?;
    argument(node, 0).filter(|value| !is_function(*value))
}

fn decides(node: Node, setter: Node) -> bool {
    !node.is("IfStatement") || leaves(node) || node.contains(setter)
}

fn is_guarded(scopes: &Scopes, nodes: &[Node], answer: &Values, read: Node, setter: Node) -> bool {
    nodes.iter().any(|node| {
        let Some(test) = test_of(*node) else { return false };
        let between = node.start() > read.start() && node.start() <= setter.end();
        between && !in_catch(*node) && decides(*node, setter) && may_have_changed(scopes, test, answer, read)
    })
}

/// Whether the setter keeps how the request went, not what it found.
fn is_status(value: Node) -> bool {
    let mut names = value
        .descendants()
        .into_iter()
        .filter(|node| node.is("Identifier"))
        .filter_map(|node| node.name());
    names.any(|name| STATUS.contains(&&*name))
}

/// The state is compared with something somewhere, as in `found.query === text`.
fn is_compared(scopes: &Scopes, setter: Node) -> bool {
    let state = setter
        .node("callee")
        .and_then(|callee| setter_pair(scopes, callee))
        .and_then(|pair| pair.state);
    let Some(state) = state else { return false };
    scopes.references(state).iter().any(|reference| {
        let around = std::iter::once(reference.identifier).chain(reference.identifier.ancestors());
        let parent = around
            .filter_map(|node| node.parent())
            .find(|parent| !MEMBER_PARTS.contains(&parent.kind()));
        parent
            .filter(|parent| parent.is("BinaryExpression"))
            .is_some_and(|parent| {
                let sides = [parent.node("left"), parent.node("right")];
                let equality = parent
                    .text("operator")
                    .is_some_and(|operator| EQUALITY.contains(&&*operator));
                equality && sides.iter().flatten().all(|side| !side.is("Literal"))
            })
    })
}

/// Another setter after the request keeps the text the answer belongs to.
fn stores_text(scopes: &Scopes, nodes: &[Node], text: &Values, read: Node) -> bool {
    nodes
        .iter()
        .filter(|node| node.start() > read.start() && !in_catch(**node))
        .any(|node| state_value(scopes, *node).is_some_and(|value| mentions_outside_awaits(scopes, value, text)))
}

/// The first setter in the function that shows an answer nobody checked.
fn late_setter<'s>(scopes: &Scopes<'_, 's>, run: &Run<'s>) -> Option<Late<'s>> {
    let mut nodes = own_nodes(run.function);
    nodes.sort_by_key(|node| node.start());
    let reads: Vec<(Node, String)> = nodes
        .iter()
        .filter_map(|node| Some((*node, reader_of(scopes, *node, &run.text)?)))
        .collect();
    let holds_read = |value: Node| reads.iter().any(|(read, _)| value.contains(*read));
    let answer = grown(Values::new(), &bindings_in(scopes, run.function), |value, values| {
        holds_read(value) || mentions(scopes, value, values)
    });
    nodes.iter().find_map(|setter| {
        let value = state_value(scopes, *setter)?;
        let (read, reader) = reads.iter().rev().find(|(read, _)| read.start() < setter.end())?;
        let shows = holds_read(value) || mentions(scopes, value, &answer);
        let marked = || {
            mentions_outside_awaits(scopes, value, &run.text)
                || is_status(value)
                || stores_text(scopes, &nodes, &run.text, *read)
                || is_compared(scopes, *setter)
                || is_guarded(scopes, &nodes, &answer, *read, *setter)
                || is_held_back(scopes, run, *read)
        };
        let unchecked = shows && !marked();
        unchecked.then(|| Late {
            setter: *setter,
            reader: reader.clone(),
        })
    })
}

/// Whether nothing on the way from the event to the request drops old answers or waits for the last one.
fn is_unchecked(scopes: &Scopes, path: &[Run]) -> bool {
    path.iter().enumerate().all(|(index, run)| {
        let next = path.get(index + 1).and_then(|next| next.call);
        !is_handled_elsewhere(scopes, run.function) && next.is_none_or(|call| !is_held_back(scopes, run, call))
    })
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let mut found: Vec<Late> = Vec::new();
    for attribute in view.nodes().filter(|node| node.is("JSXAttribute")) {
        let handler = text_handler(attribute).and_then(|expression| function_behind(scopes, expression));
        let Some(handler) = handler else { continue };
        for path in runs_of(scopes, handler) {
            let late = path
                .last()
                .filter(|_| is_unchecked(scopes, &path))
                .and_then(|run| late_setter(scopes, run));
            let is_new = |late: &Late| found.iter().all(|each| each.setter != late.setter);
            if let Some(late) = late.filter(|late| is_new(late) && !is_locked(attribute)) {
                found.push(late);
            }
        }
    }
    for Late { setter, reader } in found {
        let name = name_of(setter.node("callee")).unwrap_or_default();
        let message = format!(
            "Each change starts another `{reader}`, and answers can arrive in another order than they were asked \
             for: when an older one comes last, `{name}` shows results for an earlier value. Drop answers \
             that are not for the latest value: abort the previous request, or compare a request number \
             kept in a ref before `{name}`."
        );
        context.report_range(RULE, setter.start(), Some(setter.end()), message);
    }
}
