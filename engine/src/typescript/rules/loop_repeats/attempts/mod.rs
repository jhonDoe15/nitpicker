//! `attempt-loops.mts`: a loop that makes the same call again up to a limit and leaves once the answer says that it
//! worked, for clients that return an error instead of throwing it.
mod outcomes;

use super::bounded::pass_changes::pass_nodes;
use super::chains::{chain_arguments, inputs_so_far};
use super::followed::picked_items::{assigned_bindings, declared_bindings, takes_picked};
use super::names::{callee_name, descendants, is_consuming_call, is_function, is_tested_loop, name_of, pattern_names};
use super::paging::{
    is_arithmetic_self_update, is_counter_step, is_identifier_assignment, is_reference, names_in, result_names,
};
use crate::typescript::rules::collections::loops::enclosing_loop;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::rules::writes::retry_loops::{exits_loop, is_loop, is_retry_attempt};
use outcomes::{Attempt, Outcome, outcome_of, reads_error, reads_of};
use std::cell::RefCell;
use std::collections::HashSet;

struct Pass<'v> {
    lp: Node<'v>,
    nodes: Vec<Node<'v>>,
}

fn stepped_name(node: Node) -> Option<String> {
    if node.is("UpdateExpression") {
        return name_of(node.node("argument").filter(|argument| argument.is("Identifier")));
    }
    let steps = is_identifier_assignment(node) && is_arithmetic_self_update(node) && is_counter_step(node);
    name_of(node.node("left").filter(|_| steps))
}

fn inputs_of(call: Node) -> Vec<Node> {
    let client = if call.is("CallExpression") {
        call.node("callee")
    } else {
        call.node("tag")
    };
    client
        .into_iter()
        .chain(chain_arguments(call))
        .chain(inputs_so_far(call))
        .collect()
}

/// `picksNext`: an item read by a changing index, or taken out of a list.
fn picks_next(node: Node) -> bool {
    let indexed = node.is("MemberExpression") && node.flag("computed");
    is_consuming_call(node) || (indexed && node.node("property").is_some_and(|property| !property.is("Literal")))
}

fn is_replaced(read: Node) -> bool {
    read.parent().is_some_and(|parent| {
        parent.is("AssignmentExpression")
            && parent.text("operator").as_deref() == Some("=")
            && parent.node("left") == Some(read)
    })
}

impl<'v> Pass<'v> {
    fn limited_counters(&self) -> HashSet<String> {
        let test = self
            .lp
            .node("test")
            .map(|test| descendants(test, is_function))
            .unwrap_or_default();
        if test
            .iter()
            .any(|node| matches!(callee_name(Some(*node)).as_str(), "length" | "size"))
        {
            return HashSet::new();
        }
        let stepped: HashSet<String> = self
            .nodes
            .iter()
            .chain(&test)
            .filter_map(|node| stepped_name(*node))
            .collect();
        let tested = test
            .into_iter()
            .filter(|node| is_reference(*node))
            .filter_map(|node| name_of(Some(node)));
        tested.filter(|name| stepped.contains(name)).collect()
    }

    /// `takesAnother`: the call takes the counter, the next item of a list, or a value made from one of them.
    fn takes_another(&self, call: Node<'v>, counters: &HashSet<String>) -> bool {
        let mut bindings = declared_bindings(&self.nodes);
        bindings.extend(assigned_bindings(&self.nodes));
        takes_picked(&inputs_of(call), &bindings, &|node| {
            picks_next(node) || (is_reference(node) && name_of(Some(node)).is_some_and(|name| counters.contains(&name)))
        })
    }

    /// `takesNewValue`: the call takes a value that the pass makes anew, such as a random code.
    fn takes_new_value(&self, call: Node) -> bool {
        let read: HashSet<String> = inputs_of(call).into_iter().flat_map(names_in).collect();
        declared_bindings(&self.nodes).into_iter().any(|(target, value)| {
            let made = descendants(value, is_function);
            pattern_names(Some(target)).iter().any(|name| read.contains(name))
                && !made.iter().any(|node| node.is("AwaitExpression"))
                && made
                    .iter()
                    .any(|node| node.is("CallExpression") || node.is("NewExpression"))
        })
    }

    fn is_own_statement(&self, node: Node) -> bool {
        node.ancestors().find(|ancestor| is_loop(*ancestor)) == Some(self.lp)
    }

    fn own(&self, kind: &str) -> Vec<Node<'v>> {
        self.nodes
            .iter()
            .copied()
            .filter(|node| node.is(kind) && self.is_own_statement(*node))
            .collect()
    }

    fn is_judged(&self, read: Node) -> bool {
        let Some(body) = self.lp.node("body") else { return false };
        read.ancestors()
            .filter(|ancestor| body.contains(*ancestor))
            .any(|ancestor| match ancestor.kind() {
                "ThrowStatement" | "VariableDeclarator" => true,
                "IfStatement" => ancestor.node("test").is_some_and(|test| test.contains(read)),
                _ => false,
            })
    }

    /// `isOnlyKeptBy`: outside the branch that leaves, the answer is only tested, thrown or taken apart.
    fn is_only_kept_by(&self, branch: Node, attempt: &Attempt) -> bool {
        reads_of(&self.nodes, attempt).into_iter().all(|read| {
            read == attempt.call
                || branch.contains(read)
                || read.parent().is_some_and(|parent| parent.contains(attempt.call))
                || is_replaced(read)
                || reads_error(read)
                || self.is_judged(read)
        })
    }

    fn leaves_on_success(&self, attempt: &Attempt) -> bool {
        self.own("IfStatement").into_iter().any(|branch| {
            let outcome = branch.node("test").and_then(|test| outcome_of(test, attempt));
            let leaving = match outcome {
                Some(Outcome::Failure) => branch.node("alternate"),
                Some(Outcome::Success) => branch.node("consequent"),
                Some(Outcome::Absent) => branch.node("consequent").filter(|_| self.takes_new_value(attempt.call)),
                None => None,
            };
            leaving.is_some_and(|leaving| exits_loop(leaving) && self.is_only_kept_by(leaving, attempt))
        })
    }

    fn repeats_on(&self, attempt: &Attempt, kept: bool) -> bool {
        let (repeats, branches) = (self.own("ContinueStatement"), self.own("IfStatement"));
        let goes_on = |branch: &Node, repeat: Node| {
            let outcome = branch.node("test").and_then(|test| outcome_of(test, attempt));
            branch
                .node("consequent")
                .is_some_and(|consequent| consequent.contains(repeat))
                && outcome.is_some_and(|outcome| kept || outcome != Outcome::Success)
        };
        !repeats.is_empty()
            && repeats
                .into_iter()
                .all(|repeat| branches.iter().any(|branch| goes_on(branch, repeat)))
    }

    /// `endsUnlessFailed`: the pass ends in a statement that leaves the loop, and goes on only for a failed attempt.
    fn ends_unless_failed(&self, attempt: &Attempt) -> bool {
        let body = self.lp.node("body").filter(|body| body.is("BlockStatement"));
        let last = body.and_then(|body| body.nodes("body").last().copied());
        let Some(last) = last.filter(|last| last.is("ReturnStatement") || last.is("BreakStatement")) else {
            return false;
        };
        let kept = self.takes_new_value(attempt.call) && self.is_only_kept_by(last, attempt);
        self.repeats_on(attempt, kept)
    }
}

/// `isRepeatedAttempt`; `None` when the compiler refused.
fn is_repeated_attempt<'v>(types: &RefCell<Types>, call: Node<'v>, lp: Option<Node<'v>>) -> Option<bool> {
    let Some(lp) = lp.filter(|lp| is_tested_loop(Some(*lp))) else {
        return Some(false);
    };
    let pass = Pass {
        lp,
        nodes: pass_nodes(lp),
    };
    let counters = pass.limited_counters();
    if counters.is_empty() || pass.takes_another(call, &counters) {
        return Some(false);
    }
    let attempt = Attempt {
        call,
        names: result_names(call, &pass.nodes),
    };
    let attempted = pass.ends_unless_failed(&attempt) || pass.leaves_on_success(&attempt);
    Some(attempted && enclosing_loop(lp, types)?.is_none())
}

/// The call is one attempt of a retry loop, by a `catch` or by the answer; `None` when the compiler refused.
pub fn is_attempt<'v>(types: &RefCell<Types>, call: Node<'v>, lp: Option<Node<'v>>) -> Option<bool> {
    Some(is_retry_attempt(call, lp) || is_repeated_attempt(types, call, lp)?)
}
