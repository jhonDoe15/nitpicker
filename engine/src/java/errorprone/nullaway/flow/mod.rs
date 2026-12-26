//! The flow analysis itself: runs the steps of a body until what is known at each block no longer changes.
use super::{ABSENT, Flow, NONNULL, NULL, NULLABLE, annotated, models, strip, traced};
use super::{has_model, modelled, nullable_model, promises_value};
use crate::engine::source::{named_children, parent};
use crate::java::flow::cfg::Exit;
use crate::java::types::expr::Binding;
use crate::java::types::model::{Type, flag};
use std::collections::VecDeque;
use store::{Store, join, read, write};
use tree_sitter::Node;

mod names;
mod sides;
mod steps;
pub mod store;
mod thrown;

/// What is known at the start of each block, and the blocks to work on again.
struct Worklist {
    inputs: Vec<Option<Store>>,
    queued: Vec<bool>,
    queue: VecDeque<usize>,
}

impl Worklist {
    fn from_start(start: Store, count: usize) -> Self {
        let mut work = Self {
            inputs: vec![None; count],
            queued: vec![false; count],
            queue: VecDeque::new(),
        };
        work.inputs[0] = Some(start);
        work.queued[0] = true;
        work.queue.push_back(0);
        work
    }

    fn next(&mut self) -> Option<usize> {
        let block = self.queue.pop_front()?;
        self.queued[block] = false;
        Some(block)
    }

    fn reach(&mut self, to: usize, store: &Store) {
        if join(&mut self.inputs[to], store) && !self.queued[to] {
            self.queued[to] = true;
            self.queue.push_back(to);
        }
    }
}

impl<'a, 't> Flow<'a, 't> {
    pub fn text(&self, node: Node) -> &'a str {
        self.context.file.text_of(node)
    }

    pub fn path(&mut self, name: String) -> usize {
        let next = self.paths.len();
        *self.paths.entry(name).or_insert(next)
    }

    pub fn value(&self, node: Node) -> u8 {
        self.known(node).unwrap_or(NONNULL)
    }

    /// The ternary or switch expression that takes this node's value as its own, so that the value
    /// travels in the store and a later arm reaches the join again.
    pub fn owner(&self, node: Node) -> Option<usize> {
        if let Some(switch) = self.owners.get(&node.id()) {
            return Some(*switch);
        }
        let parent = parent(node).filter(|parent| parent.kind() == "ternary_expression")?;
        let arm = ["consequence", "alternative"]
            .into_iter()
            .any(|field| parent.child_by_field_name(field) == Some(node));
        arm.then(|| parent.id())
    }

    pub fn known(&self, node: Node) -> Option<u8> {
        self.values.get(&(node.id(), self.copy)).copied()
    }

    pub fn local(&mut self, name: Node) -> usize {
        let name = self.text(name).to_string();
        self.locals.insert(name.clone());
        self.path(name)
    }

    pub fn known_or(&mut self, store: &Store, node: Node, otherwise: u8) -> u8 {
        match self.path_of(node) {
            Some(path) if read(store, path) != ABSENT => read(store, path),
            _ => otherwise,
        }
    }

    pub fn settle(&mut self, store: &mut Store, node: Node, value: u8) {
        if let Some(path) = self.path_of(node) {
            write(store, path, value);
        }
    }

    pub fn path_of(&mut self, node: Node) -> Option<usize> {
        let name = self.name_of(node)?;
        Some(self.path(name))
    }

    pub fn arguments(call: Node<'t>) -> Vec<Node<'t>> {
        let list: Vec<Node> = call.child_by_field_name("arguments").map_or_default(named_children);
        list.into_iter()
            .filter(|argument| !argument.kind().ends_with("comment"))
            .collect()
    }
}

impl<'a, 't> Flow<'a, 't> {
    /// Evaluates one step: its value, and what the store knows afterwards.
    pub fn advance(&mut self, node: Node<'t>, store: &mut Store) {
        let value = self.step(node, store);
        self.values.insert((node.id(), self.copy), value);
        if traced(self.context, node, "steps") {
            let (name, line) = (self.name_of(node), node.start_position().row + 1);
            eprintln!(
                "TRACE {line} copy {} {} `{}` = {value} unboxes {} path {name:?}",
                self.copy,
                node.kind(),
                self.text(node).lines().next().unwrap_or(""),
                self.unboxes(node)
            );
        }
        if self.unboxes(node) {
            self.settle(store, node, NONNULL);
        }
        if let Some(owner) = self.owner(node) {
            let path = self.path(format!("(result {owner}"));
            write(store, path, value);
        }
    }

    pub fn run(&mut self, start: Store) -> Vec<Option<Store>> {
        let count = self.cfg.blocks.len();
        let mut work = Worklist::from_start(start, count);
        for _ in 0..200 * count + 1000 {
            let Some(block) = work.next() else { break };
            let Some(mut store) = work.inputs[block].clone() else {
                continue;
            };
            self.copy = self.cfg.blocks[block].copy;
            self.steps_of(block, &mut store, &mut work);
            self.leave(block, &mut store, &mut work);
        }
        work.inputs
    }

    fn steps_of(&mut self, block: usize, store: &mut Store, work: &mut Worklist) {
        let catches = self.cfg.blocks[block].catches.clone();
        for position in 0..self.cfg.blocks[block].steps.len() {
            let node = self.cfg.blocks[block].steps[position];
            // An exception leaves with what was known just before the step that throws it.
            if !catches.is_empty() {
                for handler in self.landings(&catches, &self.thrown(node)) {
                    work.reach(handler, store);
                }
            }
            self.advance(node, store);
        }
    }

    fn leave(&mut self, block: usize, store: &mut Store, work: &mut Worklist) {
        match &self.cfg.blocks[block].exit {
            Exit::End => {}
            Exit::Jump(to) => work.reach(*to, store),
            Exit::Any(all) => {
                for to in all {
                    work.reach(*to, store);
                }
            }
            Exit::Branch(test, holds, fails) => {
                let (test, holds, fails) = (*test, *holds, *fails);
                if self.unboxed_test(test) {
                    self.settle(store, test, NONNULL);
                }
                let (when_holds, when_fails) = self.sides(test, store);
                work.reach(holds, &when_holds);
                work.reach(fails, &when_fails);
            }
        }
    }
}

impl<'a, 't> Flow<'a, 't> {
    /// `z ? boxed : 0`: one arm is a primitive number and the other a number too, so javac unboxes the conditional.
    pub fn numeric_conditional(&self, expression: Node) -> bool {
        let resolver = self.context.resolver;
        let number = |kind: &Type| match kind {
            Type::Primitive(name) => *name != "boolean",
            Type::Class(name, _) => matches!(
                name.as_str(),
                "java.lang.Integer"
                    | "java.lang.Long"
                    | "java.lang.Short"
                    | "java.lang.Byte"
                    | "java.lang.Character"
                    | "java.lang.Float"
                    | "java.lang.Double"
            ),
            _ => false,
        };
        let arms: Vec<Option<Type>> = ["consequence", "alternative"]
            .into_iter()
            .map(|field| {
                expression
                    .child_by_field_name(field)
                    .and_then(|arm| resolver.type_of(arm))
            })
            .collect();
        let primitive = arms.iter().any(|arm| matches!(arm, Some(Type::Primitive(_))));
        let boolean = arms.iter().flatten().all(|arm| {
            matches!(arm, Type::Primitive("boolean"))
                || matches!(arm, Type::Class(name, _) if name == "java.lang.Boolean")
        });
        primitive && (arms.iter().all(|arm| arm.as_ref().is_some_and(number)) || boolean)
    }

    pub fn may_be_null(&mut self, expression: Node) -> bool {
        let expression = strip(expression);
        if expression.kind() == "null_literal" {
            return true;
        }
        self.takes_null(expression) && matches!(self.known(expression), Some(NULL | NULLABLE))
    }

    /// Whether an expression of this form can be null at all, whatever is known about its value.
    fn takes_null(&mut self, expression: Node) -> bool {
        let resolver = self.context.resolver;
        match expression.kind() {
            "identifier" => match resolver.binding(expression, self.text(expression)) {
                Some(Binding::Local(_)) => self.component(expression).is_none_or(|nullable| nullable),
                Some(Binding::Field(_, class, field)) => field.constant.is_none() && self.nullable_field(class, field),
                None => false,
            },
            "field_access" => self
                .field(expression)
                .is_some_and(|(class, field, _)| field.constant.is_none() && self.nullable_field(class, field)),
            "method_invocation" => self.may_return_null(expression),
            "ternary_expression" => {
                !matches!(resolver.type_of(expression), Some(Type::Primitive(_)))
                    && !self.numeric_conditional(expression)
            }
            "switch_expression" => !matches!(resolver.type_of(expression), Some(Type::Primitive(_))),
            "assignment_expression" => expression
                .child_by_field_name("operator")
                .is_some_and(|operator| operator.kind() == "="),
            _ => false,
        }
    }

    fn may_return_null(&mut self, node: Node) -> bool {
        let context = self.context;
        let resolver = context.resolver;
        let Some(call) = resolver.resolve_call(node) else {
            return false;
        };
        let loose = !annotated(context, &call.declaring);
        if loose || call.method.flags & flag::NULLABLE == 0 {
            return nullable_model(resolver, &call, loose)
                || !modelled(resolver, models::NULL_IMPLIES_NULL_PARAMETERS, &call).is_empty();
        }
        let arguments = node.child_by_field_name("arguments").map_or_default(named_children);
        let promised = promises_value(context, &call, &arguments, |argument| !self.may_be_null(argument));
        !has_model(resolver, models::NONNULL_RETURNS, &call, loose) && !promised
    }
}
