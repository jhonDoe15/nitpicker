//! The conditions of one expression checked on their own, and the `Boolean(x)` and `!!x` coercions with the tests
//! around them.
use crate::typescript::rules::decided::facts::Fact;
use crate::typescript::rules::decided::places::Places;
use crate::typescript::rules::decided::scan::Scan;
use crate::typescript::rules::support::nodes::is_function;
use crate::typescript::rules::support::view::Node;
use std::rc::Rc;

pub struct Site<'s> {
    pub node: Node<'s>,
    pub extra: Rc<Vec<Fact>>,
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

/// The reference that a `Boolean(x)` or `!!x` coerces.
pub fn coercion_of(node: Node) -> Option<Node> {
    coerced_operand(node)
        .filter(|operand| matches!(operand.kind(), "Identifier" | "MemberExpression" | "ChainExpression"))
}

fn coerced_operand(node: Node) -> Option<Node> {
    if node.is("CallExpression") {
        let callee = node.node("callee").filter(|callee| callee.is("Identifier"))?;
        let arguments = node.list("arguments");
        return if callee.name().as_deref() == Some("Boolean") && arguments.len() == 1 {
            arguments[0]
        } else {
            None
        };
    }
    let inner = node
        .node("argument")
        .filter(|inner| is_negation(node) && is_negation(*inner))?;
    inner.node("argument")
}

fn guarded_children(node: Node) -> Vec<(Node, Option<Guard>)> {
    if node.is("ConditionalExpression") {
        let (Some(test), Some(consequent), Some(alternate)) =
            (node.node("test"), node.node("consequent"), node.node("alternate"))
        else {
            return Vec::new();
        };
        return vec![
            (test, None),
            (
                consequent,
                Some(Guard {
                    test,
                    holds: true,
                    branch: consequent,
                }),
            ),
            (
                alternate,
                Some(Guard {
                    test,
                    holds: false,
                    branch: alternate,
                }),
            ),
        ];
    }
    if node.is("LogicalExpression") && node.text("operator").as_deref() != Some("??") {
        let (Some(left), Some(right)) = (node.node("left"), node.node("right")) else {
            return Vec::new();
        };
        let holds = node.text("operator").as_deref() == Some("&&");
        return vec![
            (left, None),
            (
                right,
                Some(Guard {
                    test: left,
                    holds,
                    branch: right,
                }),
            ),
        ];
    }
    node.children().into_iter().map(|child| (child, None)).collect()
}

/// `coercionSites`: the coercions of a reference inside `root`, outside nested functions.
pub fn coercion_sites<'s>(places: &Places, root: Node<'s>) -> Vec<CoercionSite<'s>> {
    if !places.coercion_in(root) {
        return Vec::new();
    }
    let mut sites = Vec::new();
    let mut pending: Vec<(Node, Vec<Guard>)> = vec![(root, Vec::new())];
    let mut at = 0;
    while at < pending.len() {
        let (node, guards) = pending[at].clone();
        at += 1;
        if let Some(operand) = coercion_of(node) {
            sites.push(CoercionSite {
                node,
                operand,
                guards: guards.clone(),
            });
        }
        if !is_function(node) {
            let children = guarded_children(node).into_iter();
            for (child, guard) in children.filter(|(child, _)| places.coercion_in(*child)) {
                let mut inner = guards.clone();
                inner.extend(guard);
                pending.push((child, inner));
            }
        }
    }
    sites
}

fn children_in_order(node: Node) -> Vec<Node> {
    let mut children = node.children();
    children.sort_by_key(Node::start);
    children
}

impl<'s> Scan<'s, '_> {
    fn branch_facts(&self, test: Node<'s>, holds: bool) -> Vec<Fact> {
        let branch = if holds { "true" } else { "false" };
        let reason = format!(
            "it is in the {branch} branch of the conditional `{}` on line {}",
            self.text(test),
            self.line(test)
        );
        let known = self.fact(test, holds, Some(reason));
        self.after_running_all(&[known], &[Some(test)])
    }

    fn after_running(&self, nodes: &[Node<'s>], facts: &Rc<Vec<Fact>>) -> Rc<Vec<Fact>> {
        let run: Vec<Option<Node<'s>>> = nodes
            .iter()
            .filter(|node| !is_function(**node))
            .map(|node| Some(*node))
            .collect();
        if facts.is_empty() || run.is_empty() {
            return Rc::clone(facts);
        }
        let kept = self.after_effects(facts, &self.effects_of(&run));
        if kept.len() == facts.len() {
            Rc::clone(facts)
        } else {
            Rc::new(kept)
        }
    }

    /// `factsAtEnd`: the facts that no part of `node` running before its last one changes.
    pub fn facts_at_end(&self, node: Node<'s>, facts: Vec<Fact>) -> Rc<Vec<Fact>> {
        let mut ran = Vec::new();
        let mut last = Some(node).filter(|node| !is_function(*node));
        while let Some(at) = last {
            let mut parts = children_in_order(at);
            last = parts.pop().filter(|part| !is_function(*part));
            ran.append(&mut parts);
        }
        self.after_running(&ran, &Rc::new(facts))
    }

    fn sites_in_order(&self, node: Node<'s>, extra: &Rc<Vec<Fact>>) -> Vec<Site<'s>> {
        let mut known = Rc::clone(extra);
        let mut sites = Vec::new();
        for child in children_in_order(node) {
            let after = self.after_running(&[child], &known);
            sites.push(Site {
                node: child,
                extra: std::mem::replace(&mut known, after),
            });
        }
        sites
    }

    fn child_sites(&self, node: Node<'s>, extra: &Rc<Vec<Fact>>) -> Vec<Site<'s>> {
        if !node.is("ConditionalExpression") {
            return self.sites_in_order(node, extra);
        }
        let (Some(test), Some(consequent), Some(alternate)) =
            (node.node("test"), node.node("consequent"), node.node("alternate"))
        else {
            return Vec::new();
        };
        let kept = self.after_running(&[test], extra);
        let branch = |holds: bool| Rc::new(kept.iter().cloned().chain(self.branch_facts(test, holds)).collect());
        vec![
            Site {
                node: test,
                extra: Rc::clone(extra),
            },
            Site {
                node: consequent,
                extra: branch(true),
            },
            Site {
                node: alternate,
                extra: branch(false),
            },
        ]
    }

    /// `sitesIn`: the test of each conditional and each `&&`/`||` chain, outside nested functions.
    pub fn sites_in(&self, expression: Node<'s>) -> Vec<Site<'s>> {
        let mut sites = Vec::new();
        if !self.places().choice_in(expression) {
            return sites;
        }
        let mut pending = vec![Site {
            node: expression,
            extra: Rc::new(Vec::new()),
        }];
        let mut at = 0;
        while at < pending.len() {
            let node = pending[at].node;
            let extra = Rc::clone(&pending[at].extra);
            at += 1;
            if is_function(node) {
                continue;
            }
            if node.is("ConditionalExpression")
                && let Some(test) = node.node("test")
            {
                sites.push(Site {
                    node: test,
                    extra: Rc::clone(&extra),
                });
            } else if node.is("LogicalExpression") && is_chain_head(node) {
                sites.push(Site {
                    node,
                    extra: Rc::clone(&extra),
                });
            }
            let children = self.child_sites(node, &extra).into_iter();
            pending.extend(children.filter(|site| self.places().choice_in(site.node)));
        }
        sites
    }
}
