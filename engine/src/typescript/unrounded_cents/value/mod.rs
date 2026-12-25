mod call;
pub mod names;
mod table;
mod whole;

use super::known::Known;
use super::product::Product;
use crate::typescript::support::nodes::Nodes;
use names::Kind;
use oxc_ast::ast::{AssignmentTarget, Expression, IdentifierReference};
use oxc_syntax::operator::{BinaryOperator, UnaryOperator};

const DEPTH: usize = 6;

#[derive(Default)]
pub struct Value {
    pub money: bool,
    pub plain: bool,
    pub owned: bool,
    percent: bool,
    divided: bool,
    silent: bool,
    whole: bool,
    constants: Option<Vec<f64>>,
}

impl Value {
    pub fn is_silent(&self) -> bool {
        self.silent || self.whole || (self.percent && !self.money && !self.plain) || self.is_exact()
    }

    pub fn is_derived(&self) -> bool {
        self.percent || self.divided
    }

    fn is_exact(&self) -> bool {
        let exact = |value: &f64| (value * 100.0).fract() == 0.0;
        self.constants
            .as_ref()
            .is_some_and(|all| !all.is_empty() && all.iter().all(exact))
    }

    fn named(&mut self, name: &str) {
        match names::kind(name) {
            Kind::Money => self.money = true,
            Kind::Plain | Kind::Soft => self.plain = true,
            Kind::Percent => self.percent = true,
            Kind::Small | Kind::Else => self.silent = true,
            Kind::Cents | Kind::Count => self.whole = true,
            Kind::Unknown => {}
        }
    }

    fn add(&mut self, other: &Value) {
        self.money |= other.money;
        self.plain |= other.plain;
        self.owned |= other.owned;
        self.percent |= other.percent;
        self.divided |= other.divided;
        self.silent |= other.silent;
    }
}

fn both(left: &Value, right: &Value) -> Value {
    let mut joined = Value::default();
    joined.add(left);
    joined.add(right);
    joined.whole = left.whole && right.whole;
    joined
}

pub struct Values<'n, 'b> {
    pub nodes: &'n Nodes<'b>,
    pub known: &'n Known,
}

impl<'b> Values<'_, 'b> {
    pub fn is_hundred(&self, expression: &Expression) -> bool {
        match expression.without_parentheses() {
            Expression::NumericLiteral(number) => number.value == 100.0,
            Expression::Identifier(name) => match self.nodes.initializer(name) {
                Some(Expression::NumericLiteral(number)) => number.value == 100.0,
                Some(_) => false,
                None => self.known.is_hundred(name.name.as_str()),
            },
            _ => false,
        }
    }

    pub fn product(&self, product: &Product<'b>) -> Value {
        if let Some(target) = product.in_place {
            return self.target(target);
        }
        let factors: Vec<Value> = product.factors.iter().map(|factor| self.of(factor, 0)).collect();
        let mut joined = factors.iter().fold(Value::default(), |mut all, each| {
            all.add(each);
            all
        });
        joined.whole = !factors.is_empty() && factors.iter().all(|each| each.whole);
        if let [only] = factors.as_slice() {
            joined.constants.clone_from(&only.constants);
        }
        joined.whole |= factors.is_empty();
        joined.whole |= self.is_checked(product) || self.has_cents_beside(product);
        joined
    }

    fn target(&self, target: &AssignmentTarget<'b>) -> Value {
        let mut value = Value::default();
        match target {
            AssignmentTarget::AssignmentTargetIdentifier(name) => value.named(name.name.as_str()),
            AssignmentTarget::StaticMemberExpression(member) => value.named(member.property.name.as_str()),
            _ => {}
        }
        value
    }

    pub fn of(&self, expression: &'b Expression<'b>, depth: usize) -> Value {
        let mut value = Value::default();
        if depth > DEPTH {
            return value;
        }
        match expression.get_inner_expression() {
            Expression::NumericLiteral(number) => {
                value.constants = Some(vec![number.value]);
                value.whole = number.value.fract() == 0.0;
            }
            Expression::Identifier(name) => value = self.identifier(name, depth),
            Expression::StaticMemberExpression(member) => {
                value = self.member(member, depth);
                value.constants = self.numbers(expression);
            }
            Expression::ComputedMemberExpression(member) => {
                value = self.element(&member.object, depth);
                value.constants = self.numbers(expression);
            }
            Expression::CallExpression(call) => value = self.called(call, depth),
            Expression::UnaryExpression(unary) => match unary.operator {
                UnaryOperator::UnaryNegation | UnaryOperator::UnaryPlus => value = self.of(&unary.argument, depth + 1),
                UnaryOperator::BitwiseNot => value.whole = true,
                _ => {}
            },
            Expression::BinaryExpression(binary) => {
                let left = self.of(&binary.left, depth + 1);
                let right = self.of(&binary.right, depth + 1);
                value = both(&left, &right);
                match binary.operator {
                    BinaryOperator::Division => {
                        value.whole = false;
                        value.divided = true;
                        if left.money && right.money {
                            value.silent = true;
                        }
                    }
                    BinaryOperator::Remainder => value.whole = left.whole,
                    BinaryOperator::BitwiseOR | BinaryOperator::ShiftRight => value.whole = true,
                    _ => {}
                }
            }
            Expression::LogicalExpression(logical) => {
                value = self.of(&logical.left, depth + 1);
                value.constants = None;
            }
            Expression::ConditionalExpression(conditional) => {
                let left = self.of(&conditional.consequent, depth + 1);
                value = both(&left, &self.of(&conditional.alternate, depth + 1));
            }
            _ => {}
        }
        value
    }

    fn identifier(&self, name: &'b IdentifierReference<'b>, depth: usize) -> Value {
        let mut value = match self.nodes.initializer(name) {
            Some(initial) => self.of(initial, depth + 1),
            None => Value::default(),
        };
        value.named(name.name.as_str());
        if value.constants.is_none() {
            value.constants = self.numbers_of(name);
        }
        value.whole |= self.known.is_whole(None, name.name.as_str());
        value
    }
}
