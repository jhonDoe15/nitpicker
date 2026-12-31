use super::{fallback, scaled};
use crate::typescript::value_flow::machine::{Machine, Rules, Write};
use crate::typescript::value_flow::{Field, Shape, Value, key_name};
use oxc_ast::ast::{AssignmentExpression, AssignmentOperator, AssignmentTarget, BindingPattern, Expression};
use oxc_span::GetSpan;

impl<'a, R: Rules<'a>> Machine<'_, 'a, R> {
    pub(super) fn assign(&mut self, assignment: &'a AssignmentExpression<'a>) -> Value<'a> {
        let value = self.evaluate(&assignment.right);
        let old = match assignment.operator {
            AssignmentOperator::Assign => None,
            _ => assignment
                .left
                .as_simple_assignment_target()
                .map(|target| match target.get_expression() {
                    Some(expression) => self.evaluate(expression),
                    None => match &assignment.left {
                        AssignmentTarget::AssignmentTargetIdentifier(id) => self.lookup(id).unwrap_or_default(),
                        other => other.as_member_expression().map_or_else(Value::plain, |member| {
                            let base = self.evaluate(member.object());
                            member
                                .static_property_name()
                                .and_then(oxc_str::JSStr::as_str)
                                .map_or_else(Value::plain, |key| self.member(&base, key))
                        }),
                    },
                }),
        };
        let value = match (old, assignment.operator) {
            (None, _) => value,
            (Some(old), AssignmentOperator::Multiplication | AssignmentOperator::Division) => scaled(&old, &value),
            (Some(old), AssignmentOperator::LogicalOr | AssignmentOperator::LogicalNullish) => fallback(old, &value),
            (Some(old), _) => old.with(&value),
        };
        match &assignment.left {
            AssignmentTarget::AssignmentTargetIdentifier(id) => {
                if let Some(symbol) = self.symbol(id) {
                    self.set((self.module, symbol), value.clone());
                }
            }
            other => {
                if let Some(member) = other.as_member_expression()
                    && let Some(key) = member.static_property_name().and_then(oxc_str::JSStr::as_str)
                {
                    let written = self.written(assignment.right.span());
                    self.store(
                        member.object(),
                        key,
                        Field {
                            value: value.clone(),
                            written,
                        },
                    );
                }
            }
        }
        value
    }

    fn store(&mut self, object: &'a Expression<'a>, key: &str, field: Field<'a>) {
        let base = self.evaluate(object);
        let write = Write {
            base: &base,
            object: self.text(object.span()),
            key,
            value: &field.value,
        };
        if self.rules.stored(&write) {
            return;
        }
        if let (Shape::Caller, Some(origin)) = (&base.shape, base.origins.first()) {
            self.overrides.insert(format!("{}.{key}", origin.path), field.value);
        } else if let Expression::Identifier(id) = object
            && let Shape::Object(known) = &base.shape
            && let Some(symbol) = self.symbol(id)
        {
            let mut changed = (**known).clone();
            changed.fields.insert(key.to_string(), field);
            self.set((self.module, symbol), Value::object(changed));
        }
    }

    pub(in crate::typescript::value_flow::machine) fn bind(
        &mut self,
        pattern: &'a BindingPattern<'a>,
        value: Value<'a>,
    ) {
        match pattern {
            BindingPattern::BindingIdentifier(id) => {
                if let Some(symbol) = id.symbol_id.get() {
                    self.set((self.module, symbol), value);
                }
            }
            BindingPattern::ObjectPattern(object) => {
                for property in &object.properties {
                    let found = match key_name(&property.key) {
                        Some(key) => self.member(&value, &key),
                        None => Value::server(),
                    };
                    self.bind(&property.value, found);
                }
                if let Some(rest) = &object.rest {
                    self.bind(&rest.argument, value);
                }
            }
            BindingPattern::ArrayPattern(array) => {
                let element = value.element();
                for item in array.elements.iter().flatten() {
                    self.bind(item, element.clone());
                }
                if let Some(rest) = &array.rest {
                    self.bind(&rest.argument, value);
                }
            }
            BindingPattern::AssignmentPattern(assigned) => {
                let given = value.stored || !value.reaching().is_empty() || matches!(value.shape, Shape::Request(_));
                let value = if given { value } else { self.evaluate(&assigned.right) };
                self.bind(&assigned.left, value);
            }
        }
    }
}
