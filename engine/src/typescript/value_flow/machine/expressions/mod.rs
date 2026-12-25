mod arithmetic;
mod writes;

pub(super) use arithmetic::{CAP, FLOOR, bounded};

use super::{Machine, Rules};
use crate::typescript::value_flow::{Field, Function, Object, Shape, Value, key_name};
use oxc_ast::ast::ArrayExpressionElement;
use oxc_ast::ast::{BinaryExpression, BinaryOperator, ChainElement, Expression, LogicalOperator};
use oxc_ast::ast::{ObjectExpression, ObjectPropertyKind, TemplateLiteral, UnaryOperator};
use oxc_span::GetSpan;

const PRICE_WORDS: [&str; 7] = ["price", "total", "subtotal", "cost", "fare", "fee", "prices"];

pub(super) fn is_price_like(name: &str) -> bool {
    crate::typescript::support::words::words(name)
        .iter()
        .any(|word| PRICE_WORDS.contains(&word.as_str()))
}

fn counts(value: &Value) -> bool {
    let Shape::Literal(text) = &value.shape else {
        return false;
    };
    let Ok(mut number) = text.parse::<f64>() else {
        return false;
    };
    if number.fract() != 0.0 || number < 2.0 {
        return false;
    }
    while number % 10.0 == 0.0 {
        number /= 10.0;
    }
    number != 1.0
}

fn is_amount_like(name: &str) -> bool {
    is_price_like(name)
        || crate::typescript::support::words::words(name)
            .iter()
            .any(|word| word == "amount")
}

pub(super) fn scaled<'a>(left: Value<'a>, right: Value<'a>) -> Value<'a> {
    let by_record = |one: &Value<'a>, other: &Value<'a>| {
        let mut origins = one.reaching();
        if other.stored && other.reaching().is_empty() {
            origins.retain(|origin| is_price_like(&origin.name) || is_price_like(&origin.path));
        } else if counts(other) {
            origins.retain(|origin| is_amount_like(&origin.name) || is_amount_like(&origin.path));
        }
        origins
    };
    let mut origins = by_record(&left, &right);
    for origin in by_record(&right, &left) {
        if !origins.contains(&origin) {
            origins.push(origin);
        }
    }
    let priced = left.priced || right.priced;
    Value {
        priced,
        ..Value::scalar(origins, left.stored || right.stored, left.secret || right.secret)
    }
}

pub(super) fn fallback<'a>(left: Value<'a>, right: Value<'a>) -> Value<'a> {
    if right.is_empty_default() || (left.reaching().is_empty() && left.stored) {
        left
    } else {
        left.with(&right)
    }
}

impl<'a, R: Rules<'a>> Machine<'_, 'a, R> {
    pub fn evaluate(&mut self, expression: &'a Expression<'a>) -> Value<'a> {
        self.steps += 1;
        if self.spent() {
            return Value::server();
        }
        match expression {
            Expression::StringLiteral(literal) => Value::literal(literal.value.as_str().unwrap_or_default()),
            Expression::NumericLiteral(number) => Value::literal(&number.value.to_string()),
            Expression::TemplateLiteral(template) => self.template(template),
            Expression::Identifier(identifier) => {
                let global = || match identifier.name.as_str() {
                    "process" => Value::server(),
                    _ => Value::plain(),
                };
                let mut value = self.lookup(identifier).unwrap_or_else(global);
                if self.written(identifier.span).is_some() {
                    value.rename(&identifier.name);
                }
                value
            }
            Expression::StaticMemberExpression(member) => {
                let base = self.evaluate(&member.object);
                self.read(base, &member.property.name, member.span)
            }
            Expression::ComputedMemberExpression(member) => {
                let base = self.evaluate(&member.object);
                let key = self.evaluate(&member.expression);
                self.indexed(base, &key, member.span)
            }
            Expression::CallExpression(call) => self.call(call),
            Expression::NewExpression(new) => self.construct(new),
            Expression::ObjectExpression(object) => self.object(object),
            Expression::ArrayExpression(array) => {
                let mut element: Option<Value<'a>> = None;
                for item in &array.elements {
                    let value = match item {
                        ArrayExpressionElement::SpreadElement(spread) => self.evaluate(&spread.argument).element(),
                        ArrayExpressionElement::Elision(_) => continue,
                        other => match other.as_expression() {
                            Some(other) => self.evaluate(other),
                            None => continue,
                        },
                    };
                    element = Some(match element {
                        Some(known) => known.or_element(value),
                        None => value,
                    });
                }
                Value::list(element.unwrap_or_default())
            }
            Expression::ArrowFunctionExpression(arrow) => {
                let shape = Shape::Function(self.module, Function::Arrow(arrow), self.this.clone().map(Into::into));
                Value::shaped(shape)
            }
            Expression::FunctionExpression(function) => {
                Value::shaped(Shape::Function(self.module, Function::Declared(function), None))
            }
            Expression::BinaryExpression(binary) => self.binary(binary),
            Expression::LogicalExpression(logical) => {
                let left = self.evaluate(&logical.left);
                let right = self.evaluate(&logical.right);
                match logical.operator {
                    LogicalOperator::And => right,
                    _ => fallback(left, right),
                }
            }
            Expression::ConditionalExpression(found) => {
                self.evaluate(&found.test);
                let then = self.evaluate(&found.consequent);
                then.either(self.evaluate(&found.alternate))
            }
            Expression::UnaryExpression(unary) => {
                let value = self.evaluate(&unary.argument);
                match unary.operator {
                    UnaryOperator::UnaryNegation | UnaryOperator::UnaryPlus => value,
                    _ => Value::plain(),
                }
            }
            Expression::AssignmentExpression(assignment) => self.assign(assignment),
            Expression::SequenceExpression(sequence) => sequence
                .expressions
                .iter()
                .map(|each| self.evaluate(each))
                .last()
                .unwrap_or_default(),
            Expression::AwaitExpression(found) => self.evaluate(&found.argument),
            Expression::ParenthesizedExpression(found) => self.evaluate(&found.expression),
            Expression::TSAsExpression(found) => self.evaluate(&found.expression),
            Expression::TSSatisfiesExpression(found) => self.evaluate(&found.expression),
            Expression::TSNonNullExpression(found) => self.evaluate(&found.expression),
            Expression::TSTypeAssertion(found) => self.evaluate(&found.expression),
            Expression::TSInstantiationExpression(found) => self.evaluate(&found.expression),
            Expression::ThisExpression(_) => self.this.clone().unwrap_or_default(),
            Expression::ChainExpression(chain) => match &chain.expression {
                ChainElement::CallExpression(call) => self.call(call),
                ChainElement::TSNonNullExpression(found) => self.evaluate(&found.expression),
                ChainElement::StaticMemberExpression(member) => {
                    let base = self.evaluate(&member.object);
                    self.read(base, &member.property.name, member.span)
                }
                ChainElement::ComputedMemberExpression(member) => {
                    let base = self.evaluate(&member.object);
                    let key = self.evaluate(&member.expression);
                    self.indexed(base, &key, member.span)
                }
                ChainElement::PrivateFieldExpression(_) => Value::plain(),
            },
            _ => Value::plain(),
        }
    }

    fn read(&mut self, base: Value<'a>, key: &str, span: oxc_span::Span) -> Value<'a> {
        let mut value = self.member(&base, key);
        if self.written(span).is_some() {
            value.rename(self.text(span));
        }
        value
    }

    fn indexed(&mut self, base: Value<'a>, key: &Value<'a>, span: oxc_span::Span) -> Value<'a> {
        let mut value = match &key.shape {
            Shape::Literal(key) if matches!(base.shape, Shape::Caller | Shape::Object(_) | Shape::Request(_)) => {
                self.member(&base, key)
            }
            _ if !base.reaching().is_empty() => base.element(),
            _ => Value::server(),
        };
        if self.written(span).is_some() {
            value.rename(self.text(span));
        }
        value
    }

    fn template(&mut self, template: &'a TemplateLiteral<'a>) -> Value<'a> {
        let mut text = String::new();
        let mut found = Value::plain();
        for (at, part) in template.quasis.iter().enumerate() {
            text.push_str(part.value.cooked.and_then(|cooked| cooked.as_str()).unwrap_or_default());
            if let Some(expression) = template.expressions.get(at) {
                let value = self.evaluate(expression);
                match &value.shape {
                    Shape::Literal(known) => text.push_str(known),
                    _ => text.push_str("{}"),
                }
                found = found.with(&value);
            }
        }
        found.shape = Shape::Literal(text.into());
        found
    }

    fn object(&mut self, object: &'a ObjectExpression<'a>) -> Value<'a> {
        let mut built = Object::default();
        for property in &object.properties {
            match property {
                ObjectPropertyKind::ObjectProperty(property) => {
                    let value = self.evaluate(&property.value);
                    let key = key_name(&property.key).unwrap_or_default();
                    let written = self.written(property.value.span());
                    built.fields.insert(key, Field { value, written });
                }
                ObjectPropertyKind::SpreadProperty(spread) => {
                    let value = self.evaluate(&spread.argument);
                    match &value.shape {
                        Shape::Object(other) => {
                            if other.rest.is_some() {
                                built.fields.clear();
                                built.rest.clone_from(&other.rest);
                            }
                            built.fields.extend(other.fields.clone());
                        }
                        _ if value.stored || !value.origins.is_empty() => {
                            built.fields.clear();
                            built.rest = Some(value);
                        }
                        _ => {}
                    }
                }
            }
        }
        Value::object(built)
    }

    fn binary(&mut self, binary: &'a BinaryExpression<'a>) -> Value<'a> {
        let left = self.evaluate(&binary.left);
        let right = self.evaluate(&binary.right);
        match binary.operator {
            BinaryOperator::Multiplication | BinaryOperator::Division => scaled(left, right),
            BinaryOperator::Addition | BinaryOperator::Subtraction => {
                let joined = left.clone().with(&right);
                match (&left.shape, &right.shape) {
                    _ if !joined.origins.is_empty() => joined,
                    (Shape::Literal(one), Shape::Literal(other)) => Value {
                        shape: Shape::Literal(format!("{one}{other}").into()),
                        ..joined
                    },
                    (Shape::Literal(one), _) => Value {
                        shape: Shape::Literal(format!("{one}{{}}").into()),
                        ..joined
                    },
                    _ => joined,
                }
            }
            BinaryOperator::Equality
            | BinaryOperator::Inequality
            | BinaryOperator::StrictEquality
            | BinaryOperator::StrictInequality => self.compared(true, &left, &right),
            BinaryOperator::LessThan
            | BinaryOperator::LessEqualThan
            | BinaryOperator::GreaterThan
            | BinaryOperator::GreaterEqualThan => self.compared(false, &left, &right),
            BinaryOperator::Instanceof | BinaryOperator::In => Value::plain(),
            _ => left.with(&right),
        }
    }

    fn compared(&mut self, equality: bool, left: &Value<'a>, right: &Value<'a>) -> Value<'a> {
        self.rules.compare(equality, left, right);
        Value {
            stored: left.stored || right.stored,
            ..Value::plain()
        }
    }
}
