//! `drain-loops.mts`: a tested loop that reads a page of rows until the page comes back empty (`take` or
//! `limit` in the query, the loop leaving on `!rows.length`), and the calls that pass that page on.
use super::bounded::counted::counted_pages::is_counted_page;
use super::bounded::numbered_pages::numbered_page_names;
use super::bounded::page_reads::{result_target, takes_page};
use super::bounded::pass_changes::pass_nodes;
use super::chains::{chain_arguments, is_call};
use super::names::{
    body_declared_names, descendants, is_function, is_tested_loop, item_names, name_of, referenced_names,
};
use crate::typescript::rules::collections::loops::Site;
use crate::typescript::rules::io_loops::parts::values::Values;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;
use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};

fn measures_emptiness(test: Node, name: &str) -> bool {
    descendants(test, is_function).into_iter().any(|node| {
        let length = node.is("MemberExpression")
            && name_of(node.node("property")).as_deref() == Some("length")
            && name_of(node.node("object")).as_deref() == Some(name);
        let negated = node.is("UnaryExpression")
            && node.text("operator").as_deref() == Some("!")
            && name_of(node.node("argument")).as_deref() == Some(name);
        length || negated
    })
}

fn assigns_tested(node: Node, tested: &HashSet<String>) -> bool {
    let left = node
        .node("left")
        .filter(|left| node.is("AssignmentExpression") && left.is("Identifier"));
    name_of(left).is_some_and(|name| tested.contains(&name))
}

fn leaves(node: Node, tested: &HashSet<String>) -> bool {
    descendants(node, is_function).into_iter().any(|each| {
        matches!(each.kind(), "BreakStatement" | "ReturnStatement" | "ThrowStatement") || assigns_tested(each, tested)
    })
}

fn ends_on_empty(lp: Node, name: &str) -> bool {
    let test = lp.node("test");
    let tested = test.map(referenced_names).unwrap_or_default();
    if test.is_some_and(|test| measures_emptiness(test, name)) {
        return true;
    }
    let Some(body) = lp.node("body") else { return false };
    descendants(body, is_function).into_iter().any(|node| {
        if node.is("IfStatement") {
            let measured = node.node("test").is_some_and(|test| measures_emptiness(test, name));
            return measured
                && node
                    .node("consequent")
                    .is_some_and(|consequent| leaves(consequent, &tested));
        }
        assigns_tested(node, &tested) && node.node("right").is_some_and(|right| measures_emptiness(right, name))
    })
}

fn uses_loop_state(call: Node, lp: Node) -> bool {
    let mut bound = body_declared_names(lp);
    bound.extend(item_names(&Site::Loop(lp)));
    chain_arguments(call)
        .into_iter()
        .any(|argument| referenced_names(argument).iter().any(|name| bound.contains(name)))
}

fn drained_name(call: Node, lp: Node) -> Option<String> {
    let name = name_of(result_target(call).filter(|target| target.is("Identifier")))?;
    let drains = takes_page(call) && !uses_loop_state(call, lp) && ends_on_empty(lp, &name);
    drains.then_some(name)
}

/// The variables a loop's page reads bind: `drained` by a read until a page is empty, `walked` by every kind of page
/// read, with the values made from those pages.
#[derive(Default)]
struct Pages {
    drained: Vec<SymbolId>,
    walked: Vec<SymbolId>,
}

/// The pages read per loop, kept for the file.
#[derive(Default)]
pub struct Drained {
    loops: HashMap<u32, Pages>,
}

fn pages_read_by<'v>(scopes: &Scopes<'_, 'v>, call: Node<'v>, lp: Node<'v>) -> Pages {
    let variable = |name: String| scopes.variable_by_name(&name, call.start());
    if let Some(name) = drained_name(call, lp) {
        return Pages {
            drained: variable(name).into_iter().collect(),
            walked: Vec::new(),
        };
    }
    Pages {
        drained: Vec::new(),
        walked: numbered_page_names(call, lp).into_iter().filter_map(variable).collect(),
    }
}

fn pages_of<'v>(values: Values<'_, '_, 'v>, lp: Node<'v>) -> Option<Pages> {
    let mut pages = Pages::default();
    let nodes = lp
        .node("body")
        .map(|body| descendants(body, is_function))
        .unwrap_or_default();
    for call in nodes.into_iter().filter(|node| is_call(*node)) {
        let read = pages_read_by(values.scopes, call, lp);
        pages.walked.extend(read.drained.iter().chain(&read.walked));
        pages.drained.extend(read.drained);
    }
    pages.walked = values.with_made(pages.walked, &Site::Loop(lp))?;
    Some(pages)
}

impl Drained {
    /// `isDrainCall`; `None` when the compiler refused.
    pub fn is_drain_call<'v>(
        &mut self,
        values: Values<'_, '_, 'v>,
        call: Node<'v>,
        lp: Option<Node<'v>>,
    ) -> Option<bool> {
        let Some(lp) = lp.filter(|lp| is_tested_loop(Some(*lp))) else {
            return Some(false);
        };
        if is_counted_page(call, lp, &pass_nodes(lp)) {
            return Some(true);
        }
        if let Entry::Vacant(slot) = self.loops.entry(lp.index) {
            slot.insert(pages_of(values, lp)?);
        }
        let Some(pages) = self.loops.get(&lp.index).filter(|pages| !pages.walked.is_empty()) else {
            return Some(false);
        };
        let inputs = chain_arguments(call);
        for variable in &pages.walked {
            for reference in values.scopes.references(*variable) {
                let taken = inputs.iter().any(|input| input.contains(reference.identifier));
                if taken && (pages.drained.contains(variable) || values.is_whole_part(reference.identifier)?) {
                    return Some(true);
                }
            }
        }
        let read = pages_read_by(values.scopes, call, lp);
        Some(!read.drained.is_empty() || !read.walked.is_empty())
    }
}
