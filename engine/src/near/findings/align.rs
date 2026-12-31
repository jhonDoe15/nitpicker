//! Lays two trees over each other in full: the template of what they share, with a hole for each differing value or
//! type, a gap for each statement only one side has, and a conflict for any other difference.
use super::context::{Context, statement_pairs};
use crate::near::judge::align::{MAX_PARAMETERS, holds_jump};
use crate::near::judge::meaning::{is_unlike, same_meaning};
use crate::near::keys::{OWN, key_of};
use crate::near::tree::{Node, Text, Tree, make};
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Clone)]
pub struct Hole {
    pub is_type: bool,
    pub left: Tree,
    pub right: Tree,
    pub deferred: bool,
    pub passable: bool,
}

#[derive(Default)]
pub struct State {
    forward: HashMap<Option<Text>, Option<Text>>,
    backward: HashMap<Option<Text>, Option<Text>>,
    numbers: HashMap<Option<Text>, usize>,
    pub renames: Vec<(Tree, Tree)>,
    pub holes: Vec<Hole>,
    hole_keys: HashMap<(String, String), usize>,
    pub gaps: usize,
    pub conflicts: usize,
    pub shared: usize,
}

fn leaf(kind: &str, value: Option<Text>) -> Tree {
    let mut node = make(kind, Vec::new());
    node.value = value;
    Arc::new(node)
}

fn same_head(left: &Node, right: &Node) -> bool {
    left.kind == right.kind
        && same_meaning(left, right)
        && left.literal == right.literal
        && left.children.len() == right.children.len()
}

fn template_of(node: &Node, children: Vec<Tree>) -> Tree {
    Arc::new(Node {
        kind: node.kind.clone(),
        children,
        value: node.value.clone(),
        item: node.item.clone(),
        binding: node.binding.clone(),
        literal: node.literal.clone(),
        commutes: node.commutes,
        ..Node::default()
    })
}

impl State {
    fn shared_leaf(&mut self, node: &Node) -> Tree {
        self.shared += 1;
        template_of(node, Vec::new())
    }

    fn conflict(&mut self) -> Tree {
        self.conflicts += 1;
        leaf("conflict", None)
    }

    fn bound_template(&mut self, left: &Node) -> Tree {
        self.shared += 1;
        let number = self.numbers.get(&left.value).copied().unwrap_or_default();
        let mut node = make("name", Vec::new());
        node.binding = Some("bound".into());
        node.value = Some(number.to_string().into());
        Arc::new(node)
    }

    fn map_bound(&mut self, left: &Tree, right: &Tree) -> Option<Tree> {
        let forward = self.forward.get(&left.value).cloned();
        let backward = self.backward.get(&right.value).cloned();
        if forward.is_some() || backward.is_some() {
            let is_same = forward == Some(right.value.clone()) && backward == Some(left.value.clone());
            return is_same.then(|| self.bound_template(left));
        }
        self.forward.insert(left.value.clone(), right.value.clone());
        self.backward.insert(right.value.clone(), left.value.clone());
        let next = self.numbers.len();
        self.numbers.insert(left.value.clone(), next);
        let written = |node: &Node| node.text.clone().or_else(|| node.value.clone());
        if written(left) != written(right) {
            self.renames.push((left.clone(), right.clone()));
        }
        Some(self.bound_template(left))
    }

    fn add_hole(&mut self, is_type: bool, left: &Tree, right: &Tree) -> Tree {
        let key = (key_of(left, &OWN), key_of(right, &OWN));
        let next = self.holes.len();
        let index = *self.hole_keys.entry(key).or_insert(next);
        if index == next {
            self.holes.push(Hole {
                is_type,
                left: left.clone(),
                right: right.clone(),
                deferred: false,
                passable: true,
            });
        }
        let passable = |node: &Node| !node.is("type") || node.text.is_some();
        let hole = &mut self.holes[index];
        hole.deferred = !is_type && !(left.is("literal") && right.is("literal"));
        hole.passable &= passable(left) && passable(right);
        let kind = if is_type { "type" } else { "value" };
        leaf("hole", Some(format!("{kind}:{index}").into()))
    }

    fn name(&mut self, left: &Tree, right: &Tree) -> Option<Tree> {
        if left.is_bound() && right.is_bound() {
            return self.map_bound(left, right);
        }
        if !left.is_bound() && !right.is_bound() && same_meaning(left, right) {
            return Some(self.shared_leaf(left));
        }
        None
    }

    fn descend(&mut self, left: &Tree, right: &Tree, is_pattern: bool) -> Tree {
        self.shared += 1;
        let children = left
            .children
            .iter()
            .zip(&right.children)
            .enumerate()
            .map(|(at, (one, other))| {
                let mut context = Context::of_child(left, at);
                context.write |= is_pattern;
                self.align(one, other, context)
            })
            .collect();
        template_of(left, children)
    }

    fn value_hole(&mut self, left: &Tree, right: &Tree, context: Context) -> Tree {
        let is_method = |node: &Node| node.is("member") || node.is("index");
        if is_unlike(left, right) || (context.callee && (is_method(left) || is_method(right))) {
            return self.conflict();
        }
        self.add_hole(false, left, right)
    }

    fn types(&mut self, left: &Tree, right: &Tree) -> Tree {
        if left.is("none") || right.is("none") {
            return leaf("none", None);
        }
        if !left.is("type") || !right.is("type") {
            return self.conflict();
        }
        if same_meaning(left, right) {
            return self.shared_leaf_sized(left);
        }
        if is_unlike(left, right) {
            return self.conflict();
        }
        self.add_hole(true, left, right)
    }

    fn shared_leaf_sized(&mut self, node: &Node) -> Tree {
        self.shared += 1;
        template_of(node, node.children.iter().map(|_| leaf("none", None)).collect())
    }

    fn block(&mut self, left: &Tree, right: &Tree, context: Context) -> Tree {
        self.shared += 1;
        let xs: Vec<&Tree> = left.children.iter().collect();
        let ys: Vec<&Tree> = right.children.iter().collect();
        let children = self.statements(&xs, &ys, context);
        template_of(left, children)
    }

    pub fn statements(&mut self, xs: &[&Tree], ys: &[&Tree], context: Context) -> Vec<Tree> {
        let (mut next_left, mut next_right) = (0, 0);
        let mut slots = Vec::new();
        for (left, right) in statement_pairs(xs, ys) {
            let gaps = (left - next_left) + (right - next_right);
            self.gaps += gaps;
            slots.extend((0..gaps).map(|_| None));
            if left < xs.len() {
                slots.push(Some((left, right)));
            }
            (next_left, next_right) = (left + 1, right + 1);
        }
        slots
            .into_iter()
            .map(|slot| match slot {
                None => leaf("gap", None),
                Some((left, right)) => self.align(xs[left], ys[right], context),
            })
            .collect()
    }

    fn structure(&mut self, left: &Tree, right: &Tree, context: Context) -> Tree {
        if left.is("block") && right.is("block") {
            return self.block(left, right, context);
        }
        if left.is("parameters") && right.is("parameters") && left.children.len() != right.children.len() {
            return leaf("parameters", None);
        }
        if same_head(left, right) {
            self.descend(left, right, false)
        } else {
            self.conflict()
        }
    }

    fn align(&mut self, left: &Tree, right: &Tree, context: Context) -> Tree {
        if left.is("none") && right.is("none") {
            return leaf("none", None);
        }
        let are_names = left.is("name") && right.is("name");
        if context.write {
            if are_names {
                return self.name(left, right).unwrap_or_else(|| self.conflict());
            }
            if !same_head(left, right) {
                return self.conflict();
            }
            return self.descend(left, right, left.is("expression"));
        }
        let categories = [left.category(), right.category()];
        if context.is_type || categories.contains(&"type") {
            return self.types(left, right);
        }
        if categories != ["expression"; 2] {
            return self.structure(left, right, context);
        }
        if are_names {
            return match self.name(left, right) {
                Some(template) => template,
                None => self.value_hole(left, right, context),
            };
        }
        if !same_head(left, right) || left.is("name") {
            return self.value_hole(left, right, context);
        }
        self.descend(left, right, false)
    }

    pub fn align_more(&mut self, left: &Tree, right: &Tree) {
        self.align(left, right, Context::default());
    }

    /// No window of statements that holds these can be shared.
    pub fn is_broken(&self) -> bool {
        self.conflicts > 0 || self.gaps > 0 || self.has_too_many_holes() || self.has_control_flow_hole()
    }

    pub fn has_control_flow_hole(&self) -> bool {
        self.holes
            .iter()
            .any(|hole| holds_jump(&hole.left) || holds_jump(&hole.right))
    }

    pub fn has_too_many_holes(&self) -> bool {
        self.holes.len() > MAX_PARAMETERS
    }
}

pub fn align_trees(left: &Tree, right: &Tree) -> (State, Tree) {
    let mut state = State::default();
    let template = state.align(left, right, Context::default());
    (state, template)
}

/// Two runs of statements as if each was a block of its own, which does not count as shared.
pub fn align_runs(left: &[&Tree], right: &[&Tree]) -> (State, Tree) {
    let mut state = State::default();
    let children = state.statements(left, right, Context::default());
    let mut block = make("block", children);
    block.value = None;
    (state, Arc::new(block))
}
