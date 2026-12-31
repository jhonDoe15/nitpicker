//! The conditions inside an expression, each with what the expression itself says before it is tested.
use super::Flow;
use super::arms::is_arm;
use crate::conditions::facts::{Facts, joined};
use crate::conditions::node::{Node, Text, Tree, same};
use std::collections::VecDeque;
use std::rc::Rc;

pub struct Site {
    pub node: Tree,
    pub extra: Facts,
    /// The arms of a `when` that are tried before this one.
    pub earlier: Vec<Tree>,
}

struct Pending<'n> {
    node: &'n Tree,
    /// The operator of the chain the node is an operand of.
    within: Option<&'n Text>,
    extra: Facts,
}

/// The operands of a chain of one operator, or the node itself when it is no such chain.
pub fn chain_operands(chain: &Tree) -> Vec<Tree> {
    fn add(node: &Tree, chain: &Node, operands: &mut Vec<Tree>) {
        if node.is("binary") && node.value == chain.value {
            for child in &node.children {
                add(child, chain, operands);
            }
        } else {
            operands.push(node.clone());
        }
    }
    let mut operands = Vec::new();
    add(chain, chain, &mut operands);
    operands
}

/// The tests of a `when` without a subject.
fn when_arms(node: &Node) -> Vec<Tree> {
    let has_subject = !node.children.first().is_some_and(|subject| subject.is("none"));
    if !node.value_is("when") || has_subject {
        return Vec::new();
    }
    let arms = node.children[1..].iter();
    arms.filter(|arm| arm.value_is("case") && arm.children.len() == 2)
        .map(|arm| arm.first().clone())
        .collect()
}

/// What each branch of a conditional knows about its test.
fn branch_facts(node: &Tree, flow: &Flow) -> [Facts; 2] {
    let test = node.first();
    [true, false].map(|holds| {
        let reason = || {
            format!(
                "it is in the {holds} branch of the conditional `{}` on line {}",
                test.shown(),
                test.line()
            )
        };
        let known = Rc::new(flow.fact(test, holds, reason).into_iter().collect());
        flow.after(&known, [test])
    })
}

/// The children that are expressions of this one: no block, no lambda and no body of an arm.
fn parts_below(node: &Node) -> Vec<&Tree> {
    let mut parts: Vec<&Tree> = node
        .children
        .iter()
        .filter(|child| !matches!(child.kind, "block" | "lambda"))
        .collect();
    if is_arm(node) {
        parts.pop();
    }
    parts
}

fn after_running<'n>(nodes: impl IntoIterator<Item = &'n Tree>, facts: &Facts, flow: &Flow) -> Facts {
    flow.after(facts, nodes.into_iter().filter(|node| !node.is("lambda")))
}

fn without_last(nodes: &[Tree]) -> &[Tree] {
    nodes.split_last().map_or(&[], |(_, before)| before)
}

/// The facts that hold once all of the node but its last part ran, when its value is known.
pub fn at_end(node: &Tree, facts: &Facts, flow: &Flow) -> Facts {
    let mut ran = Vec::new();
    let mut last = Some(node);
    while let Some(part) = last.filter(|part| !part.is("lambda")) {
        ran.extend(without_last(&part.children));
        last = part.children.last();
    }
    after_running(ran, facts, flow)
}

fn places_below<'n>(node: &'n Tree, extra: &Facts, flow: &Flow) -> Vec<(&'n Tree, Facts)> {
    let parts = parts_below(node);
    let is_branching = matches!(node.kind, "conditional" | "if");
    let mut places = Vec::new();
    let mut known = extra.clone();
    for (index, child) in node.children.iter().enumerate() {
        if parts.iter().any(|part| same(part, child)) {
            places.push((child, known.clone()));
        }
        if !is_branching || index == 0 {
            let ran = match is_arm(child) {
                true => without_last(&child.children),
                false => std::slice::from_ref(child),
            };
            known = after_running(ran, &known, flow);
        }
    }
    places
}

fn pending_below<'n>(site: &Pending<'n>, flow: &Flow) -> Vec<Pending<'n>> {
    let node = site.node;
    let within = node.value.as_ref().filter(|_| node.is_chain());
    let branches = node.is("conditional").then(|| branch_facts(node, flow));
    let branch_of = |child: &Tree| {
        let at = node.children.iter().position(|other| same(other, child))?;
        branches.as_ref()?.get(at.checked_sub(1)?)
    };
    places_below(node, &site.extra, flow)
        .into_iter()
        .map(|(child, known)| Pending {
            node: child,
            within,
            extra: match branch_of(child) {
                Some(branch) => joined(&known, branch.iter().cloned()),
                None => known,
            },
        })
        .collect()
}

pub fn sites_in(root: &Tree, flow: &Flow) -> Vec<Site> {
    let mut sites = Vec::new();
    let mut pending = VecDeque::from([Pending {
        node: root,
        within: None,
        extra: Facts::default(),
    }]);
    while let Some(item) = pending.pop_front() {
        let node = item.node;
        let is_inner_if = node.is("if") && !same(node, root);
        let tested = if node.is("conditional") || is_inner_if {
            Some(node.first())
        } else {
            (node.is_chain() && item.within != node.value.as_ref()).then_some(node)
        };
        sites.extend(tested.map(|tested| Site {
            node: tested.clone(),
            extra: item.extra.clone(),
            earlier: Vec::new(),
        }));
        let arms = when_arms(node);
        sites.extend(arms.iter().enumerate().map(|(index, arm)| Site {
            node: arm.clone(),
            extra: after_running(&arms[..index], &item.extra, flow),
            earlier: arms[..index].to_vec(),
        }));
        pending.extend(pending_below(&item, flow));
    }
    sites
}
