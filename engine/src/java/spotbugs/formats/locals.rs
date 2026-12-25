//! The string value SpotBugs knows an expression has: a constant, `intern()` or `toString()` of a known value, a
//! field the summary of its stores gives (`fields`), or a local every path into which gives the same value. A body
//! is worked out once, the first time a local of it is asked about; a lambda's body is a method of its own, so a
//! local it captures is a parameter there, with no known value.
use super::super::Context;
use crate::engine::source::{ancestor, children};
use crate::java::flow::cfg::{self, Exit};
use crate::java::types::expr::{Binding, unwrap};
use std::collections::{HashMap, VecDeque};
use tree_sitter::Node;

/// The value of each local read of a body, by node and `finally` copy: `None` when the paths disagree.
#[derive(Default)]
pub struct Values {
    known: HashMap<(usize, usize), Option<String>>,
    copies: usize,
}
type State = HashMap<String, Option<String>>;

const BODIES: &[&str] = &[
    "lambda_expression",
    "method_declaration",
    "constructor_declaration",
    "compact_constructor_declaration",
    "static_initializer",
    "class_body",
];

/// The code a node runs in, as the body the flow is worked out on.
fn body_of(node: Node) -> Option<Node> {
    let holder = ancestor(node, BODIES)?;
    match holder.kind() {
        "static_initializer" => children(holder).into_iter().find(|part| part.kind() == "block"),
        "class_body" => {
            let mut at = node;
            while let Some(up) = crate::engine::source::parent(at).filter(|up| up.id() != holder.id()) {
                at = up;
            }
            (at.kind() == "block").then_some(at)
        }
        _ => holder.child_by_field_name("body"),
    }
}

pub fn value(context: &Context, flows: &mut HashMap<usize, Values>, node: Node) -> Option<String> {
    let node = unwrap(node);
    if let Some(text) = context.resolver.constant_string(node) {
        return Some(text);
    }
    match node.kind() {
        "cast_expression" => value(context, flows, node.child_by_field_name("value")?),
        "method_invocation" => {
            let name = context.text(node.child_by_field_name("name")?);
            let bare = node
                .child_by_field_name("arguments")
                .is_some_and(|arguments| arguments.named_child_count() == 0);
            let object = node.child_by_field_name("object")?;
            let string = context
                .resolver
                .type_of(object)
                .is_some_and(|kind| kind.name() == "java.lang.String");
            (bare && string && matches!(name, "intern" | "toString"))
                .then(|| value(context, flows, object))
                .flatten()
        }
        "identifier"
            if matches!(
                context.resolver.binding(node, context.text(node)),
                Some(Binding::Local(_))
            ) =>
        {
            let body = body_of(node)?;
            let values = flows.entry(body.id()).or_insert_with(|| run(context, body));
            (0..=values.copies)
                .find_map(|copy| values.known.get(&(node.id(), copy)))
                .cloned()
                .flatten()
        }
        "identifier" | "field_access" => super::fields::value(context, node),
        _ => None,
    }
}

fn merge(one: &State, two: &State) -> State {
    let mut merged = one.clone();
    for (name, known) in two {
        merged
            .entry(name.clone())
            .and_modify(|held| *held = held.clone().filter(|_| held == known))
            .or_insert_with(|| known.clone());
    }
    merged
}

/// Works out the value of every local read of a body until nothing changes.
fn run(context: &Context, body: Node) -> Values {
    let cfg = cfg::build(context.file, body, &|_| Vec::new());
    let blocks = cfg.blocks.len();
    let mut entry: Vec<Option<State>> = vec![None; blocks];
    entry[0] = Some(State::new());
    let mut values = Values {
        copies: cfg.blocks.iter().map(|block| block.copy).max().unwrap_or(0),
        ..Values::default()
    };
    let mut pending = VecDeque::from([0]);
    let mut queued = vec![false; blocks];
    queued[0] = true;
    let mut rounds = 0;
    while let Some(block) = pending.pop_front() {
        queued[block] = false;
        rounds += 1;
        if rounds > blocks * 40 + 100 {
            break;
        }
        let Some(mut state) = entry[block].clone() else {
            continue;
        };
        let start = state.clone();
        for step in &cfg.blocks[block].steps {
            step_into(context, *step, cfg.blocks[block].copy, &mut state, &mut values);
        }
        let mut next: Vec<(usize, &State)> = match &cfg.blocks[block].exit {
            Exit::End => Vec::new(),
            Exit::Jump(to) => vec![(*to, &state)],
            Exit::Branch(_, holds, fails) => vec![(*holds, &state), (*fails, &state)],
            Exit::Any(targets) => targets.iter().map(|to| (*to, &state)).collect(),
        };
        let handlers: Vec<usize> = cfg.blocks[block]
            .catches
            .iter()
            .flatten()
            .map(|caught| caught.block)
            .collect();
        next.extend(
            handlers
                .iter()
                .flat_map(|handler| [(*handler, &start), (*handler, &state)]),
        );
        for (to, given) in next {
            let merged = entry[to]
                .as_ref()
                .map_or_else(|| given.clone(), |known| merge(known, given));
            if entry[to].as_ref() != Some(&merged) {
                entry[to] = Some(merged);
                if !queued[to] {
                    queued[to] = true;
                    pending.push_back(to);
                }
            }
        }
    }
    values
}

/// The value an expression gives in the flow: the value recorded for a local read, else what is known without it.
fn given(context: &Context, node: Node, copy: usize, values: &Values) -> Option<String> {
    let node = unwrap(node);
    if let Some(known) = values.known.get(&(node.id(), copy)) {
        return known.clone();
    }
    match node.kind() {
        "identifier"
            if matches!(
                context.resolver.binding(node, context.text(node)),
                Some(Binding::Local(_))
            ) =>
        {
            None
        }
        "cast_expression" => given(context, node.child_by_field_name("value")?, copy, values),
        "method_invocation" => {
            let name = context.text(node.child_by_field_name("name")?);
            let bare = node
                .child_by_field_name("arguments")
                .is_some_and(|arguments| arguments.named_child_count() == 0);
            let object = node.child_by_field_name("object")?;
            let string = context
                .resolver
                .type_of(object)
                .is_some_and(|kind| kind.name() == "java.lang.String");
            (bare && string && matches!(name, "intern" | "toString"))
                .then(|| given(context, object, copy, values))
                .flatten()
        }
        _ => value(context, &mut HashMap::new(), node),
    }
}

fn step_into(context: &Context, node: Node, copy: usize, state: &mut State, values: &mut Values) {
    match node.kind() {
        "variable_declarator" => {
            let held = node
                .child_by_field_name("value")
                .and_then(|value| given(context, value, copy, values));
            state.extend(
                node.child_by_field_name("name")
                    .map(|name| (context.text(name).to_string(), held)),
            );
        }
        "enhanced_for_statement" | "catch_formal_parameter" => {
            state.extend(
                node.child_by_field_name("name")
                    .map(|name| (context.text(name).to_string(), None)),
            );
        }
        "identifier"
            if matches!(
                context.resolver.binding(node, context.text(node)),
                Some(Binding::Local(_))
            ) =>
        {
            values
                .known
                .insert((node.id(), copy), state.get(context.text(node)).cloned().flatten());
        }
        "assignment_expression" | "update_expression" => {
            let target = if node.kind() == "assignment_expression" {
                node.child_by_field_name("left")
            } else {
                node.named_child(0)
            };
            let Some(target) = target.map(unwrap).filter(|target| target.kind() == "identifier") else {
                return;
            };
            if !matches!(
                context.resolver.binding(target, context.text(target)),
                Some(Binding::Local(_))
            ) {
                return;
            }
            let plain = node
                .child_by_field_name("operator")
                .is_some_and(|operator| context.text(operator) == "=");
            let held = node
                .child_by_field_name("right")
                .filter(|_| plain)
                .and_then(|right| given(context, right, copy, values));
            state.insert(context.text(target).to_string(), held);
        }
        _ => {}
    }
}
