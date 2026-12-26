//! Whether a node of the Rust rule tree matches a compiled rule, and the finding it gives.
use super::pattern::{Compare, Env};
use super::{Compiled, M, Stop};
use crate::custom::matcher::Relation;
use crate::rust::tree::{ROOT, RustTree};

pub struct Eval<'r, 't> {
    pub rule: &'r Compiled,
    pub tree: &'t RustTree,
    pub text: &'t str,
}

/// A node, what a node related to it must match, the field that one is in, and where the search for it ends.
struct Asked<'r> {
    inner: Option<&'r M>,
    stop: &'r Stop,
    field: Option<&'r str>,
    node: u32,
}

const LONGEST: usize = 80;

impl<'r> Eval<'r, '_> {
    fn compare(&self) -> Compare<'_> {
        Compare {
            tree: self.tree,
            text: self.text,
        }
    }

    fn source(&self, first: u32, last: u32) -> &str {
        let (start, end) = (
            self.tree.nodes[first as usize].start,
            self.tree.nodes[last as usize].end,
        );
        self.text.get(start..end.max(start)).unwrap_or_default()
    }

    /// The node a finding of the rule on this node is placed at, and its message, if the node matches.
    pub fn report(&self, node: u32) -> Option<(u32, String)> {
        let mut env = Env::new();
        if !self.matches(&self.rule.matcher, node, &mut env) {
            return None;
        }
        for (name, constraint) in &self.rule.constraints {
            let Some((_, taken)) = env.iter().find(|(seen, _)| seen == name).cloned() else {
                continue;
            };
            let fits = match constraint {
                M::Regex(regex) => regex.is_match(&self.joined(&taken.nodes)),
                _ => taken
                    .nodes
                    .iter()
                    .all(|id| self.matches(constraint, *id, &mut env.clone())),
            };
            if !fits {
                return None;
            }
        }
        let at = self
            .rule
            .report
            .as_deref()
            .and_then(|name| env.iter().find(|(seen, _)| *seen == name))
            .and_then(|(_, taken)| taken.nodes.first().copied());
        Some((at.unwrap_or(node), self.message(&env)))
    }

    fn joined(&self, nodes: &[u32]) -> String {
        match nodes {
            [] => String::new(),
            [only] => self.source(*only, *only).to_string(),
            [first, .., last] => self.source(*first, *last).to_string(),
        }
    }

    fn message(&self, env: &Env) -> String {
        crate::custom::matcher::metavariables::pattern()
            .replace_all(&self.rule.message, |found: &regex::Captures| {
                let Some((_, taken)) = env.iter().find(|(name, _)| *name == &found[1]) else {
                    return found[0].to_string();
                };
                let line = self
                    .joined(&taken.nodes)
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ");
                if line.chars().count() > LONGEST {
                    line.chars().take(LONGEST - 1).collect::<String>() + "…"
                } else {
                    line
                }
            })
            .into_owned()
    }

    fn matches(&self, matcher: &'r M, node: u32, env: &mut Env<'r>) -> bool {
        let mark = env.len();
        let found = match matcher {
            M::Kind(kind) => self.tree.nodes[node as usize].kind == kind,
            M::Regex(regex) => regex.is_match(self.source(node, node)),
            M::Pattern(pattern) => self.compare().node(pattern, node, env),
            M::All(list) => list.iter().all(|inner| self.matches(inner, node, env)),
            M::Any(list) => list.iter().any(|inner| self.matches(inner, node, env)),
            M::Not(inner) => {
                let found = self.matches(inner, node, env);
                env.truncate(mark);
                !found
            }
            M::Ref(index) => self.matches(&self.rule.define[*index], node, env),
            M::Relation(relation, inner, stop, field) => {
                let asked = Asked {
                    inner: inner.as_deref(),
                    stop,
                    field: field.as_deref(),
                    node,
                };
                self.related(*relation, &asked, env)
            }
        };
        if !found {
            env.truncate(mark);
        }
        found
    }

    fn stops(&self, stop: &'r Stop, node: u32) -> bool {
        match stop {
            Stop::Neighbor => true,
            Stop::End => false,
            Stop::At(boundary) => self.matches(boundary, node, &mut Env::new()),
        }
    }

    fn in_field(&self, node: u32, field: &str) -> impl Iterator<Item = u32> + '_ {
        let children = &self.tree.nodes[node as usize].children;
        let field = field.to_string();
        children
            .iter()
            .copied()
            .filter(move |kid| self.tree.nodes[*kid as usize].field == Some(field.as_str()))
    }

    fn related(&self, relation: Relation, asked: &Asked<'r>, env: &mut Env<'r>) -> bool {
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
        let tree = self.tree;
        let children = &tree.nodes[asked.node as usize].children;
        if let Some(field) = asked.field {
            return self.in_field(asked.node, field).any(|kid| self.fits(asked, kid, env));
        }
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
        let tree = self.tree;
        let (mut child, mut ancestor) = (asked.node, tree.nodes[asked.node as usize].parent);
        while ancestor != ROOT {
            let within = asked
                .field
                .is_none_or(|field| tree.nodes[child as usize].field == Some(field));
            if within && self.fits(asked, ancestor, env) {
                return true;
            }
            if self.stops(asked.stop, ancestor) {
                return false;
            }
            child = ancestor;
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
        let node = &self.tree.nodes[id as usize];
        match node.children.as_slice() {
            [only] if node.kind == "expression_statement" => Some(*only),
            _ => None,
        }
    }

    /// The siblings on one side of a node, or of the statement it is, nearest first.
    fn siblings(&self, relation: Relation, node: u32) -> Vec<u32> {
        let nodes = &self.tree.nodes;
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
