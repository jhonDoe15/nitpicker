//! `flow/sites.mts` and `coercions/coercion-sites.mts`: the conditions of one expression checked on their own,
//! and the `Boolean(x)` and `!!x` coercions with the tests around them.
use crate::typescript::rules::decided::facts::Fact;
use crate::typescript::rules::decided::scan::{is_function, Scan};
use crate::typescript::rules::support::view::Node;

pub struct Site<'s> {
    pub node: Node<'s>,
    pub extra: Vec<Fact>,
}

#[derive(Clone, Copy)]
pub struct Guard<'s> {
    pub test: Node<'s>,
    pub holds: bool,
    pub branch: Node<'s>,
}

pub struct CoercionSite<'s> {
    pub node: Node<'s>,
    pub operand: Node<'s>,
    pub guards: Vec<Guard<'s>>,
}

fn is_chain_head(node: Node) -> bool {
    let operator = node.text("operator");
    let Some(parent) = node.parent() else { return false };
    let continues = parent.is("LogicalExpression") && parent.text("operator") == operator;
    let is_ternary_test = parent.is("ConditionalExpression") && parent.node("test") == Some(node);
    matches!(operator.as_deref(), Some("&&" | "||")) && !continues && !is_ternary_test
}

fn is_negation(node: Node) -> bool {
    node.is("UnaryExpression") && node.text("operator").as_deref() == Some("!")
}

fn coerced_operand(node: Node) -> Option<Node> {
    if node.is("CallExpression") {
        let callee = node.node("callee").filter(|callee| callee.is("Identifier"))?;
        let arguments = node.list("arguments");
        return if callee.name().as_deref() == Some("Boolean") && arguments.len() == 1 { arguments[0] } else { None };
    }
    let inner = node.node("argument").filter(|inner| is_negation(node) && is_negation(*inner))?;
    inner.node("argument")
}

fn guarded_children(node: Node) -> Vec<(Node, Option<Guard>)> {
    if node.is("ConditionalExpression") {
        let (Some(test), Some(consequent), Some(alternate)) = (node.node("test"), node.node("consequent"), node.node("alternate")) else { return Vec::new() };
        return vec![(test, None), (consequent, Some(Guard { test, holds: true, branch: consequent })), (alternate, Some(Guard { test, holds: false, branch: alternate }))];
    }
    if node.is("LogicalExpression") && node.text("operator").as_deref() != Some("??") {
        let (Some(left), Some(right)) = (node.node("left"), node.node("right")) else { return Vec::new() };
        let holds = node.text("operator").as_deref() == Some("&&");
        return vec![(left, None), (right, Some(Guard { test: left, holds, branch: right }))];
    }
    node.children().into_iter().map(|child| (child, None)).collect()
}

/// `coercionSites`: the coercions of a reference inside `root`, outside nested functions.
pub fn coercion_sites(root: Node) -> Vec<CoercionSite> {
    let mut sites = Vec::new();
    let mut pending: Vec<(Node, Vec<Guard>)> = vec![(root, Vec::new())];
    let mut at = 0;
    while at < pending.len() {
        let (node, guards) = pending[at].clone();
        at += 1;
        let operand = coerced_operand(node).filter(|operand| matches!(operand.kind(), "Identifier" | "MemberExpression" | "ChainExpression"));
        if let Some(operand) = operand {
            sites.push(CoercionSite { node, operand, guards: guards.clone() });
        }
        if !is_function(node) {
            for (child, guard) in guarded_children(node) {
                let mut inner = guards.clone();
                inner.extend(guard);
                pending.push((child, inner));
            }
        }
    }
    sites
}

impl<'s> Scan<'s, '_> {
    fn branch_facts(&self, test: Node<'s>, holds: bool) -> Vec<Fact> {
        let branch = if holds { "true" } else { "false" };
        let reason = format!("it is in the {branch} branch of the conditional `{}` on line {}", self.text(test), self.line(test));
        let known = self.fact(test, holds, Some(reason));
        self.after_effects(&[known], &self.effects_of(&[Some(test)]))
    }

    fn child_sites(&self, node: Node<'s>, extra: &[Fact]) -> Vec<Site<'s>> {
        let children = node.children();
        let test = node.node("test").filter(|_| node.is("ConditionalExpression"));
        let Some(test) = test else { return children.into_iter().map(|child| Site { node: child, extra: extra.to_vec() }).collect() };
        let when_true = self.branch_facts(test, true);
        let when_false = self.branch_facts(test, false);
        children
            .into_iter()
            .map(|child| {
                let mut facts = extra.to_vec();
                if Some(child) == node.node("consequent") {
                    facts.extend(when_true.iter().cloned());
                } else if Some(child) == node.node("alternate") {
                    facts.extend(when_false.iter().cloned());
                }
                Site { node: child, extra: facts }
            })
            .collect()
    }

    /// `sitesIn`: the test of each conditional and each `&&`/`||` chain, outside nested functions.
    pub fn sites_in(&self, expression: Node<'s>) -> Vec<Site<'s>> {
        let mut sites = Vec::new();
        let mut pending = vec![Site { node: expression, extra: Vec::new() }];
        let mut at = 0;
        while at < pending.len() {
            let node = pending[at].node;
            let extra = pending[at].extra.clone();
            at += 1;
            if is_function(node) {
                continue;
            }
            if node.is("ConditionalExpression") && let Some(test) = node.node("test") {
                sites.push(Site { node: test, extra: extra.clone() });
            } else if node.is("LogicalExpression") && is_chain_head(node) {
                sites.push(Site { node, extra: extra.clone() });
            }
            let children = self.child_sites(node, &extra);
            pending.extend(children);
        }
        sites
    }
}
