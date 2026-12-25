//! Whether a node of the PMD-shaped tree matches a compiled Java rule, and the finding it gives.
use super::pattern::{Compare, Env};
use super::{Compiled, M, Stop};
use crate::custom::matcher::Relation;
use crate::java::pmd::tree::ROOT;
use crate::java::pmd::xpath::attributes;
use crate::java::pmd::xpath::eval::{Focus, Machine, Seen};
use crate::java::pmd::xpath::parse::Expr;
use crate::java::pmd::xpath::value::Item;
use std::cell::{OnceCell, RefCell};

pub struct Eval<'r, 'e, 'a, 't> {
    pub rule: &'r Compiled,
    pub machine: &'e Machine<'a, 't>,
    pub queries: &'r [Expr],
    /// The nodes each query selects in this file, in document order, worked out when first asked for.
    pub selected: &'e [OnceCell<Result<Vec<u32>, String>>],
    /// Why a query of the rule could not be answered on this file; the rule then reports nothing here.
    pub trouble: RefCell<Option<String>>,
}

const LONGEST: usize = 80;

impl<'r> Eval<'r, '_, '_, '_> {
    fn compare(&self) -> Compare<'_, '_> {
        Compare {
            tree: self.machine.tree,
            text: &self.machine.file.text,
        }
    }

    fn source(&self, first: u32, last: u32) -> &str {
        let (start, end) = (
            self.machine.tree.nodes[first as usize].start,
            self.machine.tree.nodes[last as usize].end,
        );
        self.machine.file.text.get(start..end.max(start)).unwrap_or_default()
    }

    /// The nodes a query selects, or why it cannot be answered here.
    pub fn selected(&self, index: usize) -> Result<Vec<u32>, String> {
        let found = self.selected[index].get_or_init(|| {
            let machine = self.machine;
            let mut env = crate::java::pmd::xpath::value::Env::default();
            let query = &self.queries[index];
            let watched = attributes::may_reach_unrecorded(query).then(Seen::default);
            let before = machine.seen.replace(watched);
            let result = machine.eval(
                query,
                &Focus {
                    item: Some(&Item::Node(0)),
                    position: 1,
                    size: 1,
                },
                &mut env,
            );
            let read = machine.seen.replace(before);
            if let Some(trouble) = machine.trouble.borrow_mut().take() {
                return Err(trouble);
            }
            if let Some((node, name)) = read
                .iter()
                .flat_map(|read| &read.pairs)
                .find(|(node, name)| attributes::listed_as_unrecorded(node, name))
            {
                return Err(format!(
                    "the engine does not record @{name} on {node}, and a custom rule has no PMD to fall back on"
                ));
            }
            let mut nodes: Vec<u32> = result
                .items()
                .iter()
                .filter_map(|item| match item {
                    Item::Node(id) => Some(*id),
                    _ => None,
                })
                .collect();
            nodes.sort_unstable();
            nodes.dedup();
            Ok(nodes)
        });
        if let Err(trouble) = found {
            self.trouble.borrow_mut().get_or_insert_with(|| trouble.clone());
        }
        found.clone()
    }

    /// The node a finding of the rule on this node is placed at, and its message, if the node matches.
    pub fn report(&self, node: u32) -> Option<(u32, String)> {
        let env = self.matched(node)?;
        let at = self
            .rule
            .report
            .as_deref()
            .and_then(|name| env.iter().find(|(seen, _)| *seen == name))
            .and_then(|(_, taken)| taken.nodes.first().copied());
        Some((at.unwrap_or(node), self.message(&env, &[])))
    }

    /// What the rule's match captured on this node, if the node matches it and its `where`.
    pub fn matched(&self, node: u32) -> Option<Env<'r>> {
        let mut env = Env::new();
        if !self.matches(&self.rule.matcher, node, &mut env) {
            return None;
        }
        for (name, constraint) in &self.rule.constraints {
            let Some((_, taken)) = env.iter().find(|(seen, _)| seen == name).cloned() else {
                continue;
            };
            let fits = match (&taken.text, constraint) {
                (Some(text), M::Regex(regex)) => regex.is_match(text),
                _ => taken
                    .nodes
                    .iter()
                    .all(|id| self.matches(constraint, *id, &mut env.clone())),
            };
            if !fits {
                return None;
            }
        }
        Some(env)
    }

    /// The rule's message with each `$NAME` filled in: from `given` first, then from what the match captured.
    pub fn message(&self, env: &Env, given: &[(String, String)]) -> String {
        crate::custom::matcher::metavariables::pattern()
            .replace_all(&self.rule.message, |found: &regex::Captures| {
                let given = given
                    .iter()
                    .find(|(name, _)| *name == found[1])
                    .map(|(_, text)| text.clone());
                let taken = env.iter().find(|(name, _)| *name == &found[1]).map(|(_, taken)| taken);
                let text = match (given, taken) {
                    (Some(text), _) => text,
                    (None, Some(taken)) => self.taken(taken),
                    (None, None) => return found[0].to_string(),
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

    fn taken(&self, taken: &super::pattern::Bound) -> String {
        match (&taken.text, taken.nodes.as_slice()) {
            (Some(text), _) => text.to_string(),
            (None, []) => String::new(),
            (None, [first, .., last]) => self.source(*first, *last).to_string(),
            (None, [only]) => self.source(*only, *only).to_string(),
        }
    }

    fn matches(&self, matcher: &'r M, node: u32, env: &mut Env<'r>) -> bool {
        let mark = env.len();
        let tree = self.machine.tree;
        let found = match matcher {
            M::Kind(kind) => tree.nodes[node as usize].name == kind,
            M::Regex(regex) => regex.is_match(self.source(node, node)),
            M::Pattern(pattern) => self.compare().node(pattern, node, env),
            M::XPath(index) => self
                .selected(*index)
                .is_ok_and(|nodes| nodes.binary_search(&node).is_ok()),
            M::All(list) => list.iter().all(|inner| self.matches(inner, node, env)),
            M::Any(list) => list.iter().any(|inner| self.matches(inner, node, env)),
            M::Not(inner) => {
                let found = self.matches(inner, node, env);
                env.truncate(mark);
                !found
            }
            M::Ref(index) => self.matches(&self.rule.define[*index], node, env),
            M::Type(name, exact) => self.machine.type_is(
                &Focus {
                    item: Some(&Item::Node(node)),
                    position: 1,
                    size: 1,
                },
                name,
                *exact,
            ),
            M::Annotated(name) => self.machine.has_annotation(
                &Focus {
                    item: Some(&Item::Node(node)),
                    position: 1,
                    size: 1,
                },
                name,
            ),
            M::Relation(relation, inner, stop) => self.related(*relation, inner.as_deref(), stop, node, env),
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

    fn related(&self, relation: Relation, inner: Option<&'r M>, stop: &'r Stop, node: u32, env: &mut Env<'r>) -> bool {
        let tree = self.machine.tree;
        let test = |candidate: u32, env: &mut Env<'r>| inner.is_none_or(|inner| self.matches(inner, candidate, env));
        match relation {
            Relation::Has => match stop {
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
            Relation::Inside => {
                let mut ancestor = tree.nodes[node as usize].parent;
                while ancestor != ROOT {
                    if test(ancestor, env) {
                        return true;
                    }
                    if self.stops(stop, ancestor) {
                        return false;
                    }
                    ancestor = tree.nodes[ancestor as usize].parent;
                }
                false
            }
            Relation::Precedes | Relation::Follows => {
                let statement = |id: u32| {
                    tree.nodes[id as usize].name == "ExpressionStatement" && tree.nodes[id as usize].children.len() == 1
                };
                let wrapped = |id: u32| {
                    let parent = tree.nodes[id as usize].parent;
                    if parent != ROOT && statement(parent) {
                        parent
                    } else {
                        id
                    }
                };
                let anchor = wrapped(node);
                let parent = tree.nodes[anchor as usize].parent;
                if parent == ROOT {
                    return false;
                }
                let siblings = &tree.nodes[parent as usize].children;
                let Some(at) = siblings.iter().position(|sibling| *sibling == anchor) else {
                    return false;
                };
                let order: Box<dyn Iterator<Item = &u32>> = match relation {
                    Relation::Precedes => Box::new(siblings[at + 1..].iter()),
                    _ => Box::new(siblings[..at].iter().rev()),
                };
                for sibling in order {
                    let inner_call = statement(*sibling).then(|| tree.nodes[*sibling as usize].children[0]);
                    if test(*sibling, env) || inner_call.is_some_and(|call| test(call, env)) {
                        return true;
                    }
                    if self.stops(stop, *sibling) {
                        return false;
                    }
                }
                false
            }
        }
    }
}
