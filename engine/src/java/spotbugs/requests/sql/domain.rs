//! What each expression of a body leaves behind for `FindSqlInjection`.
use super::super::super::idioms::concat::operands;
use super::super::walk::{Domain, State, walk};
use super::{Sql, Value};
use crate::engine::source::named_children;
use crate::java::types::expr::Binding;
use tree_sitter::Node;

impl<'a> Domain<'a> for Sql<'_, 'a> {
    type Value = Value;

    fn value(&mut self, node: Node<'a>, state: &mut State<Value>) -> Value {
        let context = self.context;
        match node.kind() {
            "string_literal" => context.resolver.constant_string(node).map_or(Value::Safe, Value::Text),
            "identifier" => {
                if let Some(held) = state.get(context.text(node)) {
                    return held.clone();
                }
                match context.resolver.binding(node, context.text(node)) {
                    _ if self.text_of_constant(node).is_some() => Value::Safe,
                    Some(Binding::Field(..)) if self.static_field(node) => Value::Safe,
                    Some(Binding::Field(..)) => Value::unknown(),
                    _ => Value::Parameter(context.text(node).to_string()),
                }
            }
            "field_access" => {
                if let Some(object) = node.child_by_field_name("object") {
                    self.value(object, state);
                }
                match self.static_field(node) || self.text_of_constant(node).is_some() {
                    true => Value::Safe,
                    false => Value::unknown(),
                }
            }
            "parenthesized_expression" => node
                .named_child(0)
                .map_or(Value::Safe, |inner| self.value(inner, state)),
            "method_invocation" => self.called(node, state),
            "object_creation_expression" => self.created(node, state),
            "binary_expression" if self.plus(node) => {
                if self.text_of_constant(node).is_some() {
                    return Value::Safe;
                }
                let mut parts = Vec::new();
                operands(context, node, &mut parts);
                self.concatenated(None, parts, state)
            }
            "assignment_expression" => {
                let (Some(left), Some(right)) = (node.child_by_field_name("left"), node.child_by_field_name("right"))
                else {
                    return Value::Safe;
                };
                let appends = node
                    .child_by_field_name("operator")
                    .is_some_and(|operator| context.text(operator) == "+=");
                let value = match appends {
                    true => {
                        let held = self.value(left, state);
                        let mut parts = Vec::new();
                        operands(context, right, &mut parts);
                        self.concatenated(Some(held), parts, state)
                    }
                    false => self.value(right, state),
                };
                if left.kind() == "identifier" {
                    state.insert(context.text(left).to_string(), value.clone());
                } else {
                    self.value(left, state);
                }
                value
            }
            "ternary_expression" => {
                if let Some(condition) = node.child_by_field_name("condition") {
                    self.value(condition, state);
                }
                let mut other = state.clone();
                let left = node
                    .child_by_field_name("consequence")
                    .map_or(Value::Safe, |part| self.value(part, state));
                let right = node
                    .child_by_field_name("alternative")
                    .map_or(Value::Safe, |part| self.value(part, &mut other));
                self.join(&left, &right)
            }
            "switch_expression" => {
                if let Some(after) = walk(self, node, state.clone()) {
                    *state = after;
                }
                Value::unknown()
            }
            "cast_expression" => {
                if let Some(value) = node.child_by_field_name("value") {
                    self.value(value, state);
                }
                Value::unknown()
            }
            "array_access" => {
                for part in named_children(node) {
                    self.value(part, state);
                }
                Value::unknown()
            }
            "lambda_expression" | "class_body" => Value::Safe,
            _ => {
                for part in named_children(node) {
                    self.value(part, state);
                }
                Value::Safe
            }
        }
    }

    fn join(&self, left: &Value, right: &Value) -> Value {
        match (left, right) {
            (Value::Unsafe(one), Value::Unsafe(two)) => Value::Unsafe(one.either(*two)),
            (Value::Unsafe(built), _) | (_, Value::Unsafe(built)) => Value::Unsafe(*built),
            (Value::Text(one), Value::Text(two)) if one == two => Value::Text(one.clone()),
            (Value::Parameter(one), Value::Parameter(two)) if one == two => Value::Parameter(one.clone()),
            (Value::Safe, Value::Safe) => Value::Safe,
            (Value::Builder(one), Value::Builder(two)) => Value::Builder(one.either(*two)),
            _ => Value::unknown(),
        }
    }

    fn declare(&mut self, name: Node<'a>, value: Option<Value>, state: &mut State<Value>) {
        let value = value.unwrap_or_else(Value::unknown);
        state.insert(self.context.text(name).to_string(), value);
    }
}
