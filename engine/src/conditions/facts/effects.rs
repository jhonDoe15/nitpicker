//! What running a part of a unit can change, and so which facts still hold after it.
use super::{Fact, Facts};
use crate::conditions::node::{Names, Node, NodeMap, Tree, any, each};
use crate::typescript::rules::logic_terms::ValueModel;
use crate::typescript::rules::logic_terms::purity::is_pure_method;
use std::rc::Rc;

#[derive(Default, Debug)]
pub struct Effects {
    writes: Names,
    member_write: bool,
    call: bool,
    opaque: bool,
}

impl Effects {
    fn is_none(&self) -> bool {
        self.writes.is_empty() && !self.member_write && !self.call && !self.opaque
    }

    fn add(&mut self, other: &Effects) {
        self.writes.extend(other.writes.iter().cloned());
        self.member_write |= other.member_write;
        self.call |= other.call;
        self.opaque |= other.opaque;
    }

    fn leaves(&self, fact: &Fact, mutable: &Names) -> bool {
        if self.opaque || (!self.writes.is_empty() && fact.names.iter().any(|name| self.writes.contains(name))) {
            return false;
        }
        let reaches = self.call || self.member_write;
        !(reaches && (fact.reads_members || fact.names.iter().any(|name| mutable.contains(name))))
    }

    pub fn after(&self, facts: &Facts, mutable: &Names) -> Facts {
        if self.is_none() || facts.iter().all(|fact| self.leaves(fact, mutable)) {
            return facts.clone();
        }
        let kept = facts.iter().filter(|fact| self.leaves(fact, mutable));
        Rc::new(kept.cloned().collect())
    }
}

pub fn names_of(node: &Tree) -> Names {
    let mut names = Names::default();
    add_names(node, &mut names);
    names
}

fn add_names(node: &Tree, names: &mut Names) {
    each(node, &mut |part| {
        if let Some(name) = part.value.as_ref().filter(|_| part.is("name")) {
            names.insert(name.clone());
        }
    });
}

pub fn reads_members(node: &Tree) -> bool {
    any(node, &|part| matches!(part.kind, "member" | "index" | "call" | "new"))
}

/// The parts of the node that it gives a new value.
fn written_targets(node: &Node) -> &[Tree] {
    let one = |at: usize| node.children.get(at..=at).unwrap_or_default();
    match node.kind {
        "assign" | "update" => one(0),
        "declare" | "foreach" => one(1),
        "statement" => match node.value.as_deref() {
            Some("delete") => &node.children,
            Some("catch") => node.children.len().checked_sub(2).map(one).unwrap_or_default(),
            Some("item") => one(1),
            _ => &[],
        },
        _ => &[],
    }
}

pub fn written_names(node: &Node, names: &mut Vec<crate::conditions::node::Text>) {
    for target in written_targets(node) {
        names.extend(names_of(target));
    }
}

pub fn is_boolean_conversion(callee: &Node) -> bool {
    callee.is_name("free") && callee.value_is("bool")
}

fn is_pure_callee(callee: &Node) -> bool {
    let receiver = callee.children.first().filter(|receiver| receiver.is("name"));
    callee.is("member")
        && is_pure_method(
            receiver.map(|receiver| receiver.value.as_deref().unwrap_or("undefined")),
            callee.value.as_deref().unwrap_or("undefined"),
        )
}

fn is_effect(node: &Node) -> bool {
    match node.kind {
        "new" => true,
        "expression" => node.value_in(&["await", "yield", "yield from"]),
        "call" => {
            let callee = node.first();
            !node.model.is_some_and(ValueModel::is_stable) && !is_boolean_conversion(callee) && !is_pure_callee(callee)
        }
        _ => false,
    }
}

/// Whether the value names a node of the language that the tree says no more about: `yield_expression:...`.
fn is_unread(node: &Node) -> bool {
    if !matches!(node.kind, "statement" | "expression") || !node.children.is_empty() {
        return false;
    }
    let value = node.value.as_deref().unwrap_or_default();
    let Some((kind, rest)) = value.split_once(':') else {
        return false;
    };
    let names_kind = !kind.is_empty()
        && kind.bytes().all(|byte| byte.is_ascii_alphabetic() || byte == b'_')
        && !is_inert(kind, rest);
    names_kind
}

/// The size of an array type and a method reference do nothing.
fn is_inert(kind: &str, rest: &str) -> bool {
    let is_word = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_';
    match kind {
        "dimensions" => !rest.is_empty() && rest.replace("[]", "").is_empty(),
        "reference" | "method_reference" => rest.split_once("::").is_some_and(|(owner, method)| {
            owner.bytes().all(|byte| is_word(byte) || byte == b'.') && !method.is_empty() && method.bytes().all(is_word)
        }),
        _ => false,
    }
}

/// The effects of the parts of a unit, each worked out once.
#[derive(Default)]
pub struct EffectTable(NodeMap<Rc<Effects>>);

impl EffectTable {
    fn read(&mut self, node: &Tree, is_root: bool) -> Rc<Effects> {
        if let Some(known) = self.0.get(node) {
            return known.clone();
        }
        if node.is("lambda") && !is_root {
            return Rc::default();
        }
        let below: Vec<Rc<Effects>> = node
            .children
            .iter()
            .map(|child| self.read(child, false))
            .filter(|effects| !effects.is_none())
            .collect();
        let mut own = Effects {
            call: is_effect(node),
            opaque: is_unread(node),
            ..Effects::default()
        };
        for target in written_targets(node) {
            add_names(target, &mut own.writes);
            own.member_write |= reads_members(target);
        }
        let effects = match &below[..] {
            [only] if own.is_none() => only.clone(),
            _ => {
                for effects in &below {
                    own.add(effects);
                }
                Rc::new(own)
            }
        };
        self.0.insert(node, effects.clone());
        effects
    }

    pub fn of<'n>(&mut self, nodes: impl IntoIterator<Item = &'n Tree>) -> Effects {
        let mut all = Effects::default();
        for node in nodes.into_iter().filter(|node| !node.is("none")) {
            all.add(&self.read(node, true));
        }
        all
    }
}
