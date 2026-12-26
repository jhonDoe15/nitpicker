//! `effects.mts` and `effect-merge.mts`: what running some syntax may change (names it assigns, any member
//! write, any call that is not pure), and which facts survive it.
use super::facts::Fact;
use super::scan::{Scan, inside, pattern_names};
use crate::typescript::rules::logic_terms::estree::to_term;
use crate::typescript::rules::logic_terms::purity::is_side_effect_free;
use crate::typescript::rules::support::nodes::is_function;
use crate::typescript::rules::support::view::Node;
use std::collections::HashSet;
use std::rc::Rc;

#[derive(Default, Debug)]
pub struct Effects {
    pub writes: HashSet<String>,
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

impl<'s> Scan<'s, '_> {
    fn is_pure_call(&self, node: Node) -> bool {
        node.is("CallExpression") && is_side_effect_free(&to_term(node, self.file.text), false)
    }

    fn add_effect(&self, effects: &mut Effects, node: Node<'s>) {
        if let Some(target) = written(node) {
            effects.writes.extend(pattern_names(target));
            effects.member_write =
                effects.member_write || inside(target).iter().any(|inner| inner.is("MemberExpression"));
        }
        let is_call = node.is("CallExpression") || node.is("TaggedTemplateExpression");
        effects.call = effects.call
            || EFFECTS.contains(&node.kind())
            || (is_call && !self.is_pure_call(node))
            || (node.is("MemberExpression") && self.has_unsteady_read(node));
    }

    fn effect_tree(&self, node: Node<'s>, is_root: bool) -> Rc<Effects> {
        if let Some(known) = self.effects.borrow().get(&node.index) {
            return Rc::clone(known);
        }
        if is_function(node) && !is_root {
            return Rc::new(Effects::default());
        }
        let below: Vec<Rc<Effects>> = node
            .children()
            .into_iter()
            .map(|child| self.effect_tree(child, false))
            .collect();
        let mut own = merged(&below);
        self.add_effect(&mut own, node);
        let own = Rc::new(own);
        self.effects.borrow_mut().insert(node.index, Rc::clone(&own));
        own
    }

    /// `effectsOf`: kept for every node below, so nested statements are not walked again.
    pub fn effects_of(&self, nodes: &[Option<Node<'s>>]) -> Rc<Effects> {
        let parts: Vec<Rc<Effects>> = nodes
            .iter()
            .flatten()
            .map(|root| self.effect_tree(*root, true))
            .collect();
        Rc::new(merged(&parts))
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
