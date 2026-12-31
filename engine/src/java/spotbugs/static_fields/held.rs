//! What a static field is known to hold at each write of it: `null` or a value, learnt from tests, calls on it and
//! writes. A static call, a boxed value and a lock make SpotBugs forget every field. A local that was given a field
//! stands for it.
use super::Code;
use super::events::{Field, boxes, field, local};
use crate::engine::source::parent;
use crate::java::flow::cfg::{self, Cfg, Exit};
use crate::java::spotbugs::Context;
use crate::java::spotbugs::dumb::numbers::values::operator;
use crate::java::types::expr::unwrap;
use std::collections::{BTreeMap, HashMap};
use tree_sitter::Node;

type Key = (String, String);
const ROUNDS: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holds {
    Null,
    Value,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct State {
    fields: BTreeMap<Key, Holds>,
    copies: BTreeMap<String, Key>,
}

fn key(field: &Field) -> Key {
    (field.class.clone(), field.name.clone())
}

impl State {
    fn join(&self, other: &State) -> State {
        let same = |one: &BTreeMap<Key, Holds>, two: &BTreeMap<Key, Holds>| {
            one.iter()
                .filter(|(key, held)| two.get(*key) == Some(*held))
                .map(|(key, held)| (key.clone(), *held))
                .collect()
        };
        State {
            fields: same(&self.fields, &other.fields),
            copies: self
                .copies
                .iter()
                .filter(|(name, key)| other.copies.get(*name) == Some(*key))
                .map(|(name, key)| (name.clone(), key.clone()))
                .collect(),
        }
    }

    /// The field an expression reads, directly or through a local.
    fn read(&self, context: &Context, node: Node) -> Option<Key> {
        let node = unwrap(node);
        match local(context, node) {
            Some(name) => self.copies.get(name).cloned(),
            None => field(context, node).as_ref().map(key),
        }
    }

    fn write(&mut self, context: &Context, written: &Field, value: Option<Node>) {
        let written = key(written);
        let after = value.and_then(|value| match unwrap(value).kind() {
            "null_literal" => Some(Holds::Null),
            _ => {
                let read = self.read(context, value)?;
                self.fields.get(&read).copied()
            }
        });
        self.copies.retain(|_, copied| *copied != written);
        self.fields.remove(&written);
        if let Some(after) = after {
            self.fields.insert(written, after);
        }
    }

    fn store(&mut self, context: &Context, name: &str, value: Option<Node>) {
        let read = value.and_then(|value| self.read(context, value));
        self.copies.remove(name);
        if let Some(read) = read {
            self.copies.insert(name.to_string(), read);
        }
    }

    fn apply(&mut self, context: &Context, step: Node) {
        if boxes(context, step) {
            *self = State::default();
        }
        match step.kind() {
            "variable_declarator" => {
                if let Some(name) = step.child_by_field_name("name") {
                    self.store(context, context.text(name), step.child_by_field_name("value"));
                }
            }
            "assignment_expression" => {
                let Some(left) = step.child_by_field_name("left") else {
                    return;
                };
                let value = step
                    .child_by_field_name("right")
                    .filter(|_| operator(context, step) == "=");
                if let Some(name) = local(context, left) {
                    self.store(context, name, value);
                } else if let Some(written) = field(context, left) {
                    self.write(context, &written, value);
                } else {
                    self.used(context, unwrap(left).child_by_field_name("object"));
                }
            }
            "method_invocation" => {
                let is_static = context
                    .resolver
                    .resolve_call(step)
                    .is_some_and(|call| call.method.is_static);
                if is_static {
                    *self = State::default();
                } else {
                    self.used(context, step.child_by_field_name("object"));
                }
            }
            "field_access" => self.used(context, step.child_by_field_name("object")),
            "array_access" => self.used(context, step.child_by_field_name("array")),
            "parenthesized_expression"
                if parent(step).is_some_and(|holder| holder.kind() == "synchronized_statement") =>
            {
                *self = State::default();
            }
            _ => {}
        }
    }

    fn used(&mut self, context: &Context, node: Option<Node>) {
        if let Some(read) = node.and_then(|node| self.read(context, node)) {
            self.fields.insert(read, Holds::Value);
        }
    }

    /// The state where a test holds or fails.
    fn tested(&self, context: &Context, test: Node, holds: bool) -> State {
        let mut next = self.clone();
        let test = unwrap(test);
        let side = |name: &str| test.child_by_field_name(name).map(unwrap);
        let (left, right) = (side("left"), side("right"));
        if test.kind() == "instanceof_expression" {
            if holds {
                next.used(context, left);
            }
            return next;
        }
        let equal = match operator(context, test) {
            "==" => holds,
            "!=" => !holds,
            _ => return next,
        };
        let null = |node: Option<Node>| node.is_some_and(|node| node.kind() == "null_literal");
        let tested = match (null(left), null(right)) {
            (true, false) => right,
            (false, true) => left,
            _ => None,
        };
        if let Some(read) = tested.and_then(|tested| self.read(context, tested)) {
            next.fields.insert(read, if equal { Holds::Null } else { Holds::Value });
        }
        next
    }
}

/// Whether running a node can throw, so that a handler runs with what is known before it.
fn throws(step: Node) -> bool {
    let kinds = [
        "method_invocation",
        "object_creation_expression",
        "array_creation_expression",
        "field_access",
        "array_access",
        "cast_expression",
        "throw_statement",
    ];
    kinds.contains(&step.kind())
}

fn flows(context: &Context, graph: &Cfg, block: usize, start: &State) -> Vec<(usize, State)> {
    let mut state = start.clone();
    for step in &graph.blocks[block].steps {
        state.apply(context, *step);
    }
    let mut next = match &graph.blocks[block].exit {
        Exit::End => Vec::new(),
        Exit::Jump(to) => vec![(*to, state.clone())],
        Exit::Branch(node, holds, fails) => vec![
            (*holds, state.tested(context, *node, true)),
            (*fails, state.tested(context, *node, false)),
        ],
        Exit::Any(all) => all.iter().map(|to| (*to, state.clone())).collect(),
    };
    let caught: Vec<usize> = graph.blocks[block]
        .catches
        .iter()
        .flatten()
        .map(|catch| catch.block)
        .collect();
    if caught.is_empty() {
        return next;
    }
    let mut state = start.clone();
    for step in &graph.blocks[block].steps {
        if throws(*step) {
            next.extend(caught.iter().map(|to| (*to, state.clone())));
        }
        state.apply(context, *step);
    }
    next
}

fn entries(context: &Context, graph: &Cfg) -> Vec<Option<State>> {
    let mut entry: Vec<Option<State>> = vec![None; graph.blocks.len()];
    entry[0] = Some(State::default());
    for _ in 0..ROUNDS {
        let mut changed = false;
        for block in 0..entry.len() {
            let Some(start) = entry[block].clone() else { continue };
            for (to, value) in flows(context, graph, block, &start) {
                let merged = entry[to].as_ref().map_or_else(|| value.clone(), |old| old.join(&value));
                if entry[to].as_ref() != Some(&merged) {
                    entry[to] = Some(merged);
                    changed = true;
                }
            }
        }
        if !changed {
            return entry;
        }
    }
    vec![None; graph.blocks.len()]
}

/// What the field each assignment writes is known to hold just before it, by the assignment's id.
pub fn before_writes(code: &Code) -> HashMap<usize, Holds> {
    let context = code.context;
    let member = code.method.member;
    let body = member
        .child_by_field_name("body")
        .filter(|_| matches!(member.kind(), "method_declaration" | "constructor_declaration"));
    let Some(body) = body else { return HashMap::new() };
    let graph = cfg::build_with(context.file, body, &|_| Vec::new(), true);
    let mut found: HashMap<usize, Option<Holds>> = HashMap::new();
    for (block, start) in entries(context, &graph).into_iter().enumerate() {
        let Some(mut state) = start else { continue };
        for step in &graph.blocks[block].steps {
            let written = (step.kind() == "assignment_expression")
                .then(|| step.child_by_field_name("left"))
                .flatten()
                .and_then(|left| field(context, left));
            if let Some(written) = written {
                let held = state
                    .fields
                    .get(&key(&written))
                    .copied()
                    .filter(|_| !boxes(context, *step));
                found
                    .entry(step.id())
                    .and_modify(|known| {
                        if *known != held {
                            *known = None;
                        }
                    })
                    .or_insert(held);
            }
            state.apply(context, *step);
        }
    }
    found
        .into_iter()
        .filter_map(|(node, held)| held.map(|held| (node, held)))
        .collect()
}
