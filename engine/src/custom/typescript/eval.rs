//! Whether a node matches a compiled rule, and the finding it gives.
use super::pattern::{Compare, Env};
use super::{Compiled, M, Stop};
use crate::custom::matcher::Relation;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::{Node, Value, View};

pub struct Eval<'r, 't> {
    pub rule: &'r Compiled,
    pub text: &'t str,
    pub siblings: &'t Siblings,
    pub scopes: &'t Scopes<'t, 't>,
    pub types: Option<&'t std::cell::RefCell<crate::typescript::rules::typed::types::Types>>,
}

/// The children of each parent asked about, in source order, kept for the file.
#[derive(Default)]
pub struct Siblings(std::cell::RefCell<std::collections::HashMap<u32, std::rc::Rc<Vec<(u32, u32)>>>>);

impl Siblings {
    fn of(&self, parent: Node) -> std::rc::Rc<Vec<(u32, u32)>> {
        self.0
            .borrow_mut()
            .entry(parent.index)
            .or_insert_with(|| {
                let mut children = parent.children();
                children.sort_by_key(|child| (child.start(), child.index));
                std::rc::Rc::new(children.iter().map(|child| (child.start(), child.index)).collect())
            })
            .clone()
    }
}

const LONGEST: usize = 80;

impl<'r> Eval<'r, '_> {
    fn source(&self, start: u32, end: u32) -> &str {
        self.text.get(start as usize..end as usize).unwrap_or_default()
    }

    /// What the rule's match captured on this node, if the node matches it and its `where`.
    pub fn matched(&self, node: Node) -> Option<Env<'r>> {
        let mut env = Env::new();
        if !self.matches(&self.rule.matcher, node, &mut env) {
            return None;
        }
        for (name, constraint) in &self.rule.constraints {
            let taken = env
                .iter()
                .find(|(seen, _)| seen == name)
                .map(|(_, nodes)| nodes.clone())
                .unwrap_or_default();
            if !taken
                .iter()
                .all(|index| self.matches(constraint, node.view.at(*index), &mut env.clone()))
            {
                return None;
            }
        }
        Some(env)
    }

    /// Where the finding of the rule on this node starts and ends, and its message, if the node matches.
    pub fn report(&self, node: Node) -> Option<(u32, u32, String)> {
        let env = self.matched(node)?;
        let nodes = |name: &str| {
            env.iter()
                .find(|(seen, _)| *seen == name)
                .map(|(_, nodes)| nodes.as_slice())
        };
        let (start, end) = match self.rule.report.as_deref().and_then(nodes) {
            Some([first, .., last]) => (node.view.at(*first).start(), node.view.at(*last).end()),
            Some([only]) => (node.view.at(*only).start(), node.view.at(*only).end()),
            _ => (node.start(), node.end()),
        };
        Some((start, end, self.message(node.view, &env, &[])))
    }

    /// The rule's message with each `$NAME` filled in: from `given` first, then from what the match captured.
    pub fn message(&self, view: &View, env: &Env, given: &[(String, String)]) -> String {
        let named = crate::custom::matcher::metavariables::pattern();
        named
            .replace_all(&self.rule.message, |found: &regex::Captures| {
                let text = match given.iter().find(|(name, _)| *name == found[1]) {
                    Some((_, text)) => text.clone(),
                    None => {
                        let Some((_, nodes)) = env.iter().find(|(name, _)| *name == &found[1]) else {
                            return found[0].to_string();
                        };
                        self.taken(view, nodes)
                    }
                };
                let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
                if line.chars().count() > LONGEST {
                    line.chars().take(LONGEST - 1).collect::<String>() + "…"
                } else {
                    line
                }
            })
            .into_owned()
    }

    fn taken(&self, view: &View, nodes: &[u32]) -> String {
        match nodes {
            [] => String::new(),
            [first, .., last] => self.source(view.at(*first).start(), view.at(*last).end()).to_string(),
            [only] => self.source(view.at(*only).start(), view.at(*only).end()).to_string(),
        }
    }

    fn matches<'p>(&self, matcher: &'p M, node: Node, env: &mut Env<'p>) -> bool
    where
        'r: 'p,
    {
        let mark = env.len();
        let found = match matcher {
            M::Kind(kind) => node.kind() == kind,
            M::Regex(regex) => regex.is_match(self.source(node.start(), node.end())),
            M::Pattern(view, root) => Compare.node(view.at(*root), node, env),
            M::All(list) => list.iter().all(|inner| self.matches(inner, node, env)),
            M::Any(list) => list.iter().any(|inner| self.matches(inner, node, env)),
            M::Not(inner) => {
                let found = self.matches(inner, node, env);
                env.truncate(mark);
                !found
            }
            M::Ref(index) => self.matches(&self.rule.define[*index], node, env),
            M::Type(name, exact) => self
                .types
                .is_some_and(|types| super::types::matches(types, node, name, *exact)),
            M::Imports(module, name) => super::imports::matches(self.scopes, node, module, name.as_deref()),
            M::Relation(relation, inner, stop, field) => {
                self.related(*relation, inner.as_deref(), stop, field.as_deref(), node, env)
            }
        };
        if !found {
            env.truncate(mark);
        }
        found
    }

    fn related<'p>(
        &self,
        relation: Relation,
        inner: Option<&'p M>,
        stop: &'p Stop,
        field: Option<&str>,
        node: Node,
        env: &mut Env<'p>,
    ) -> bool
    where
        'r: 'p,
    {
        let test = |candidate: Node, env: &mut Env<'p>| inner.is_none_or(|inner| self.matches(inner, candidate, env));
        match (relation, field) {
            (Relation::Has, Some(field)) => in_field(node, field).into_iter().any(|child| test(child, env)),
            (Relation::Has, None) => match stop {
                Stop::Neighbor => node.children().into_iter().any(|child| test(child, env)),
                Stop::End => node.subtree().any(|child| test(child, env)),
                Stop::At(boundary) => {
                    let mut stack = node.children();
                    while let Some(child) = stack.pop() {
                        if test(child, env) {
                            return true;
                        }
                        if !self.matches(boundary, child, &mut Env::new()) {
                            stack.extend(child.children());
                        }
                    }
                    false
                }
            },
            (Relation::Inside, _) => {
                let within = |ancestor: Node| {
                    field.is_none_or(|field| in_field(ancestor, field).iter().any(|child| child.contains(node)))
                };
                for ancestor in node.ancestors().filter(|ancestor| !ancestor.kind().is_empty()) {
                    if within(ancestor) && test(ancestor, env) {
                        return true;
                    }
                    let stops = match stop {
                        Stop::Neighbor => true,
                        Stop::End => false,
                        Stop::At(boundary) => self.matches(boundary, ancestor, &mut Env::new()),
                    };
                    if stops {
                        return false;
                    }
                }
                false
            }
            (Relation::Precedes | Relation::Follows, _) => {
                let Some(parent) = node.parent() else { return false };
                let siblings = self.siblings.of(parent);
                let Ok(at) = siblings.binary_search(&(node.start(), node.index)) else {
                    return false;
                };
                let order: Box<dyn Iterator<Item = &(u32, u32)>> = match relation {
                    Relation::Precedes => Box::new(siblings[at + 1..].iter()),
                    _ => Box::new(siblings[..at].iter().rev()),
                };
                for sibling in order.map(|(_, index)| node.view.at(*index)) {
                    if test(sibling, env) {
                        return true;
                    }
                    let stops = match stop {
                        Stop::Neighbor => true,
                        Stop::End => false,
                        Stop::At(boundary) => self.matches(boundary, sibling, &mut Env::new()),
                    };
                    if stops {
                        return false;
                    }
                }
                false
            }
        }
    }
}

/// The nodes in a field: the node, or the items of the list.
fn in_field<'v>(node: Node<'v>, field: &str) -> Vec<Node<'v>> {
    match node.get(field) {
        Value::Node(_) => node.node(field).into_iter().collect(),
        Value::List(..) => node.nodes(field),
        _ => Vec::new(),
    }
}
