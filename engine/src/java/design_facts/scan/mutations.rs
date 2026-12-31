//! Which call's result is changed afterwards.
use super::CallFact;
use crate::java::design_facts::ast::{Ast, Id, Kind};
use crate::java::design_facts::facts::CREATED;
use crate::java::design_facts::resolve::{Ctx, Project};
use std::collections::{HashMap, HashSet};

const MUTATORS: &str = "add addAll addFirst addLast push pop put putAll putIfAbsent remove removeAll removeIf \
    removeFirst removeLast retainAll clear set sort replaceAll compute computeIfAbsent computeIfPresent merge poll \
    pollFirst pollLast offer offerFirst offerLast append insert delete deleteCharAt setCharAt setLength reverse";
const VIEWS: &str = "iterator listIterator descendingIterator subList entrySet keySet values headMap tailMap subMap \
    headSet tailSet subSet descendingMap descendingSet navigableKeySet descendingKeySet";
const DECLARED: &str = "List Map Set Collection Deque Queue SortedMap SortedSet NavigableMap NavigableSet \
    BlockingQueue BlockingDeque ConcurrentMap";

fn listed(words: &str, word: &str) -> bool {
    words.split_whitespace().any(|one| one == word)
}

#[derive(Default)]
pub(super) struct Mutations {
    reassigned: HashSet<String>,
    /// The fact of each recorded call node.
    facts: HashMap<Id, usize>,
    pending: HashMap<Id, String>,
    /// The facts whose results a local holds.
    aliases: HashMap<usize, Vec<usize>>,
}

fn mutate(fact: &mut CallFact, how: &str) {
    fact.mutation.get_or_insert_with(|| how.to_string());
}

impl Mutations {
    pub(super) fn new(ast: &Ast, block: Id) -> Mutations {
        let mut mutations = Mutations::default();
        mutations.collect_reassigned(ast, block);
        mutations
    }

    fn collect_reassigned(&mut self, ast: &Ast, id: Id) {
        let variable = match ast.kind(id) {
            Kind::Assign(variable, _) | Kind::Compound(variable, _) => Some(*variable),
            Kind::Unary {
                step: true, operand, ..
            } => Some(*operand),
            _ => None,
        };
        if let Some(Kind::Identifier(name)) = variable.map(|variable| ast.kind(ast.unparen(variable))) {
            self.reassigned.insert(name.clone());
        }
        ast.children(id, &mut |child| self.collect_reassigned(ast, child));
    }

    pub(super) fn register(&mut self, call: Id, fact: &mut CallFact, at: usize) {
        if let Some(how) = self.pending.remove(&call) {
            mutate(fact, &how);
        }
        self.facts.insert(call, at);
    }

    pub(super) fn declared(&mut self, project: &Project, ctx: &Ctx, name: &str, init: Option<Id>) {
        let Some(local) = ctx.lookup(name) else { return };
        self.aliases.remove(&local);
        let mut found = Vec::new();
        self.results(&project.ast, init, &mut found);
        if !found.is_empty() && !self.reassigned.contains(name) {
            self.aliases.insert(local, found);
        }
    }

    fn results(&self, ast: &Ast, value: Option<Id>, found: &mut Vec<usize>) {
        let Some(value) = value.map(|value| ast.unwrap(value)) else {
            return;
        };
        if let Kind::Conditional(_, yes, no) = ast.kind(value) {
            self.results(ast, Some(*yes), found);
            self.results(ast, Some(*no), found);
            return;
        }
        found.extend(self.facts.get(&value));
    }

    pub(super) fn invoked(&mut self, project: &Project, ctx: &Ctx, calls: &mut [CallFact], tree: Id) {
        let ast = &project.ast;
        let Kind::Invoke { select, arguments, .. } = ast.kind(tree) else {
            return;
        };
        let Kind::Select(base, name) = ast.kind(*select) else {
            return;
        };
        let receiver = ast.unparen(*base);
        if let Some(first) = arguments
            .first()
            .filter(|_| self.static_mutator(project, ctx, receiver, name))
        {
            self.attach(ast, ctx, calls, *first, name);
        } else if listed(MUTATORS, name) {
            self.mutated(project, ctx, calls, receiver, name);
        }
    }

    fn static_mutator(&self, project: &Project, ctx: &Ctx, receiver: Id, name: &str) -> bool {
        let Kind::Identifier(word) = project.ast.kind(receiver) else {
            return false;
        };
        let names = match word.as_str() {
            "Collections" => "sort shuffle reverse swap fill addAll",
            "Arrays" => "sort fill",
            _ => "",
        };
        listed(names, name)
            && ctx.lookup(word).is_none()
            && project.bare_field(word, ctx.owner).is_none()
            && project.resolve_simple(word, ctx.site()).is_none()
    }

    fn mutated(&mut self, project: &Project, ctx: &Ctx, calls: &mut [CallFact], receiver: Id, how: &str) {
        let ast = &project.ast;
        let mut source = receiver;
        while let Kind::Invoke { select, .. } = ast.kind(source)
            && let Kind::Select(base, name) = ast.kind(*select)
            && listed(VIEWS, name)
            && project.resolve(source, ctx).is_none()
        {
            source = ast.unparen(*base);
        }
        if source != receiver {
            self.attach(ast, ctx, calls, source, how);
            return;
        }
        let ty = project.type_of(Some(receiver), ctx);
        let raw = ty.raw(&project.types);
        if ty.project().is_none() && (CREATED.contains(&raw) || listed(DECLARED, raw)) {
            self.attach(ast, ctx, calls, receiver, how);
        }
    }

    pub(super) fn assigned(&mut self, project: &Project, ctx: &Ctx, calls: &mut [CallFact], variable: Id) {
        let ast = &project.ast;
        match ast.kind(ast.unparen(variable)) {
            Kind::ArrayAccess(array, _) => {
                let array = ast.unparen(*array);
                if project.type_of(Some(array), ctx).is_array() {
                    self.attach(ast, ctx, calls, array, "assign");
                }
            }
            Kind::Select(base, _) => {
                let base = ast.unparen(*base);
                if project.type_of(Some(base), ctx).project().is_some() {
                    self.attach(ast, ctx, calls, base, "assign");
                }
            }
            _ => {}
        }
    }

    fn attach(&mut self, ast: &Ast, ctx: &Ctx, calls: &mut [CallFact], target: Id, how: &str) {
        let value = ast.unwrap(target);
        if let Kind::Conditional(_, yes, no) = ast.kind(value) {
            self.attach(ast, ctx, calls, *yes, how);
            self.attach(ast, ctx, calls, *no, how);
            return;
        }
        let local = match ast.kind(value) {
            Kind::Identifier(name) => ctx.lookup(name),
            _ => None,
        };
        let found = local.and_then(|local| self.aliases.get(&local));
        match found {
            Some(found) => found.iter().for_each(|at| mutate(&mut calls[*at], how)),
            None if matches!(ast.kind(value), Kind::Invoke { .. }) => {
                self.pending.entry(value).or_insert_with(|| how.to_string());
            }
            None => {}
        }
    }
}
