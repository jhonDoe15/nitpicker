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
                self.related(*relation, inner.as_deref(), stop, field.as_deref(), node, env)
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

    fn related(
        &self,
        relation: Relation,
        inner: Option<&'r M>,
        stop: &'r Stop,
        field: Option<&str>,
        node: u32,
        env: &mut Env<'r>,
    ) -> bool {
        let tree = self.tree;
        let test = |candidate: u32, env: &mut Env<'r>| inner.is_none_or(|inner| self.matches(inner, candidate, env));
        match (relation, field) {
            (Relation::Has, Some(field)) => self.in_field(node, field).any(|kid| test(kid, env)),
            (Relation::Has, None) => match stop {
                Stop::Neighbor => tree.nodes[node as usize].children.iter().any(|kid| test(*kid, env)),
                Stop::End => (node + 1..=tree.last[node as usize]).any(|below| test(below, env)),
                Stop::At(_) => {
                    let mut stack: Vec<u32> = tree.nodes[node as usize].children.iter().rev().copied().collect();
                    while let Some(kid) = stack.pop() {
                        if test(kid, env) {
                            return true;
                        }
                        if !self.stops(stop, kid) {
                            stack.extend(tree.nodes[kid as usize].children.iter().rev());
                        }
                    }
                    false
                }
            },
            (Relation::Inside, _) => {
                let (mut child, mut ancestor) = (node, tree.nodes[node as usize].parent);
                while ancestor != ROOT {
                    let within = field.is_none_or(|field| tree.nodes[child as usize].field == Some(field));
                    if within && test(ancestor, env) {
                        return true;
                    }
                    if self.stops(stop, ancestor) {
                        return false;
                    }
                    child = ancestor;
                    ancestor = tree.nodes[ancestor as usize].parent;
                }
                false
            }
            (Relation::Precedes | Relation::Follows, _) => self.sibling(relation, &test, stop, node, env),
        }
    }

    /// `precedes` and `follows`: a later or earlier sibling, an expression standing for the statement it is.
    fn sibling(
        &self,
        relation: Relation,
        test: &dyn Fn(u32, &mut Env<'r>) -> bool,
        stop: &'r Stop,
        node: u32,
        env: &mut Env<'r>,
    ) -> bool {
        let tree = self.tree;
        let statement = |id: u32| {
            tree.nodes[id as usize].kind == "expression_statement" && tree.nodes[id as usize].children.len() == 1
        };
        let parent = tree.nodes[node as usize].parent;
        let anchor = if parent != ROOT && statement(parent) {
            parent
        } else {
            node
        };
        let holder = tree.nodes[anchor as usize].parent;
        if holder == ROOT {
            return false;
        }
        let siblings = &tree.nodes[holder as usize].children;
        let Some(at) = siblings.iter().position(|sibling| *sibling == anchor) else {
            return false;
        };
        let order: Box<dyn Iterator<Item = &u32>> = match relation {
            Relation::Precedes => Box::new(siblings[at + 1..].iter()),
            _ => Box::new(siblings[..at].iter().rev()),
        };
        for sibling in order {
            let inner = statement(*sibling).then(|| tree.nodes[*sibling as usize].children[0]);
            if test(*sibling, env) || inner.is_some_and(|inner| test(inner, env)) {
                return true;
            }
            if self.stops(stop, *sibling) {
                return false;
            }
        }
        false
    }
}
