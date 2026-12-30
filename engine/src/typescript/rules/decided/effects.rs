//! `effects.mts` and `effect-merge.mts`: what running some syntax may change (names it assigns, any member
//! write, any call that is not pure), and which facts survive it.
use super::facts::Fact;
use super::scan::{Scan, inside, pattern_names};
use crate::typescript::rules::logic_terms::estree::is_pure_node;
use crate::typescript::rules::support::nodes::is_function;
use crate::typescript::rules::support::view::Node;
use rustc_hash::FxHashSet;
use std::rc::Rc;

#[derive(Default, Debug)]
pub struct Effects {
    pub writes: FxHashSet<String>,
    pub member_write: bool,
    pub call: bool,
}

const EFFECTS: [&str; 4] = [
    "AwaitExpression",
    "YieldExpression",
    "NewExpression",
    "ImportExpression",
];

pub fn merged(parts: &[Rc<Effects>]) -> Effects {
    Effects {
        writes: parts.iter().flat_map(|part| part.writes.iter().cloned()).collect(),
        member_write: parts.iter().any(|part| part.member_write),
        call: parts.iter().any(|part| part.call),
    }
}

/// The node a write targets: `written` of `effects.mts`.
fn written(node: Node) -> Option<Node> {
    match node.kind() {
        "AssignmentExpression" => node.node("left"),
        "UpdateExpression" => node.node("argument"),
        "VariableDeclarator" => node.node("id"),
        "ForOfStatement" | "ForInStatement" => node.node("left"),
        "CatchClause" => node.node("param"),
        "UnaryExpression" if node.text("operator").as_deref() == Some("delete") => node.node("argument"),
        _ => None,
    }
}

impl Effects {
    fn is_none(&self) -> bool {
        !(self.member_write || self.call) && self.writes.is_empty()
    }
}

/// The effects of all the parts: those of the only part that has any, or the shared `none`.
fn joined(mut parts: Vec<Rc<Effects>>, none: &Rc<Effects>) -> Rc<Effects> {
    parts.retain(|part| !part.is_none());
    if parts.len() > 1 {
        return Rc::new(merged(&parts));
    }
    parts.pop().unwrap_or_else(|| Rc::clone(none))
}

impl<'s> Scan<'s, '_> {
    /// Whether the node itself calls; the reads below it are looked at on their own.
    fn calls(&self, node: Node<'s>) -> bool {
        match node.kind() {
            "CallExpression" => !is_pure_node(node),
            "TaggedTemplateExpression" => true,
            "MemberExpression" => self.is_unsteady_read(node),
            kind => EFFECTS.contains(&kind),
        }
    }

    fn own_effects(&self, node: Node<'s>, is_call_known: bool) -> Effects {
        let target = written(node);
        Effects {
            writes: target.map(pattern_names).into_iter().flatten().collect(),
            member_write: target.is_some_and(|target| inside(target).iter().any(|inner| inner.is("MemberExpression"))),
            call: !is_call_known && self.calls(node),
        }
    }

    fn effect_tree(&self, node: Node<'s>, is_root: bool) -> Rc<Effects> {
        if let Some(known) = self.effects.borrow().get(&node.index) {
            return Rc::clone(known);
        }
        if is_function(node) && !is_root {
            return Rc::clone(&self.no_effects);
        }
        let mut parts: Vec<Rc<Effects>> = node
            .held()
            .map(|child| self.effect_tree(child, false))
            .filter(|part| !part.is_none())
            .collect();
        let own = self.own_effects(node, parts.iter().any(|part| part.call));
        if !own.is_none() {
            parts.push(Rc::new(own));
        }
        let own = joined(parts, &self.no_effects);
        self.effects.borrow_mut().insert(node.index, Rc::clone(&own));
        own
    }

    /// `effectsOf`: kept for every node below, so nested statements are not walked again.
    pub fn effects_of(&self, nodes: &[Option<Node<'s>>]) -> Rc<Effects> {
        let parts = nodes.iter().flatten().map(|root| self.effect_tree(*root, true));
        joined(parts.collect(), &self.no_effects)
    }

    /// `after_effects` of the effects of `nodes`, which are not looked for when there is no fact to lose. The effects
    /// of a function given as a root are kept for its later visits, so they are always looked for.
    pub fn after_running_all(&self, facts: &[Fact], nodes: &[Option<Node<'s>>]) -> Vec<Fact> {
        if facts.is_empty() && !nodes.iter().flatten().any(|node| is_function(*node)) {
            return Vec::new();
        }
        self.after_effects(facts, &self.effects_of(nodes))
    }

    fn survives(&self, known: &Fact, effects: &Effects) -> bool {
        if known.names.iter().any(|name| effects.writes.contains(name)) {
            return false;
        }
        if (effects.call || effects.member_write) && known.reads_members {
            return false;
        }
        !(effects.call && known.names.iter().any(|name| self.is_mutable(name)))
    }

    /// `afterEffects`: the facts that still hold after the effects.
    pub fn after_effects(&self, facts: &[Fact], effects: &Effects) -> Vec<Fact> {
        facts
            .iter()
            .filter(|known| self.survives(known, effects))
            .cloned()
            .collect()
    }
}
