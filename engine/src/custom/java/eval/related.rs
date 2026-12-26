//! Whether a node stands as a matcher asks to one that matches: around it, in it, before it or after it.
use super::super::pattern::Env;
use super::super::{M, Stop};
use super::Eval;
use crate::custom::matcher::Relation;
use crate::java::pmd::tree::ROOT;

/// A node, what a node related to it must match, and where the search for that one ends.
pub struct Asked<'r> {
    pub inner: Option<&'r M>,
    pub stop: &'r Stop,
    pub node: u32,
}

impl<'r> Eval<'r, '_, '_, '_> {
    fn stops(&self, stop: &'r Stop, node: u32) -> bool {
        match stop {
            Stop::Neighbor => true,
            Stop::End => false,
            Stop::At(boundary) => self.matches(boundary, node, &mut Env::new()),
        }
    }

    pub(super) fn related(&self, relation: Relation, asked: &Asked<'r>, env: &mut Env<'r>) -> bool {
        match relation {
            Relation::Has => self.has(asked, env),
            Relation::Inside => self.is_inside(asked, env),
            Relation::Precedes | Relation::Follows => self.is_beside(relation, asked, env),
        }
    }

    fn fits(&self, asked: &Asked<'r>, candidate: u32, env: &mut Env<'r>) -> bool {
        asked.inner.is_none_or(|inner| self.matches(inner, candidate, env))
    }

    fn has(&self, asked: &Asked<'r>, env: &mut Env<'r>) -> bool {
        let tree = self.machine.tree;
        let children = &tree.nodes[asked.node as usize].children;
        match asked.stop {
            Stop::Neighbor => children.iter().any(|kid| self.fits(asked, *kid, env)),
            Stop::End => (asked.node + 1..=tree.last[asked.node as usize]).any(|below| self.fits(asked, below, env)),
            Stop::At(_) => {
                let mut stack: Vec<u32> = children.iter().rev().copied().collect();
                while let Some(kid) = stack.pop() {
                    if self.fits(asked, kid, env) {
                        return true;
                    }
                    if !self.stops(asked.stop, kid) {
                        stack.extend(tree.nodes[kid as usize].children.iter().rev());
                    }
                }
                false
            }
        }
    }

    fn is_inside(&self, asked: &Asked<'r>, env: &mut Env<'r>) -> bool {
        let tree = self.machine.tree;
        let mut ancestor = tree.nodes[asked.node as usize].parent;
        while ancestor != ROOT {
            if self.fits(asked, ancestor, env) {
                return true;
            }
            if self.stops(asked.stop, ancestor) {
                return false;
            }
            ancestor = tree.nodes[ancestor as usize].parent;
        }
        false
    }

    /// `precedes` and `follows`: a later or earlier sibling, an expression standing for the statement it is.
    fn is_beside(&self, relation: Relation, asked: &Asked<'r>, env: &mut Env<'r>) -> bool {
        for sibling in self.siblings(relation, asked.node) {
            let expression = self.only_expression(sibling);
            if self.fits(asked, sibling, env) || expression.is_some_and(|found| self.fits(asked, found, env)) {
                return true;
            }
            if self.stops(asked.stop, sibling) {
                return false;
            }
        }
        false
    }

    /// The expression an expression statement consists of.
    fn only_expression(&self, id: u32) -> Option<u32> {
        let node = &self.machine.tree.nodes[id as usize];
        match node.children.as_slice() {
            [only] if node.name == "ExpressionStatement" => Some(*only),
            _ => None,
        }
    }

    /// The siblings on one side of a node, or of the statement it is, nearest first.
    fn siblings(&self, relation: Relation, node: u32) -> Vec<u32> {
        let nodes = &self.machine.tree.nodes;
        let around = nodes[node as usize].parent;
        let is_statement = around != ROOT && self.only_expression(around).is_some();
        let anchor = if is_statement { around } else { node };
        let parent = nodes[anchor as usize].parent;
        if parent == ROOT {
            return Vec::new();
        }
        let siblings = &nodes[parent as usize].children;
        let Some(at) = siblings.iter().position(|sibling| *sibling == anchor) else {
            return Vec::new();
        };
        match relation {
            Relation::Precedes => siblings[at + 1..].to_vec(),
            _ => siblings[..at].iter().rev().copied().collect(),
        }
    }
}
