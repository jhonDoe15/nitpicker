//! Code that runs or not, depending on what was found.
use super::statements::can_leave;
use super::{Flow, Run, What};
use crate::typescript::failures::reads::values::{Kind, Value};
use crate::typescript::failures::signs::empty::Empty;
use oxc_ast::ast::{BinaryExpression, ConditionalExpression, Expression, IfStatement, LogicalExpression};
use oxc_span::GetSpan;
use oxc_syntax::operator::{BinaryOperator, LogicalOperator, UnaryOperator};

impl<'b> Run<'_, 'b> {
    pub(super) fn branch(&mut self, branch: &'b IfStatement<'b>) -> Flow {
        let test = self.value(&branch.test);
        if self.has_thrown {
            return Flow::Returned;
        }
        let Some(is_taken) = test.truth().filter(|_| test.own) else {
            return self.either(branch);
        };
        let (taken, other) = match is_taken {
            true => (Some(&branch.consequent), branch.alternate.as_ref()),
            false => (branch.alternate.as_ref(), Some(&branch.consequent)),
        };
        if let Some(other) = other {
            self.skip_whole(other.span());
        }
        let flow = taken.map_or(Flow::Next, |taken| self.because(|run| run.statement(taken)));
        if flow == Flow::Returned && !self.has_thrown && self.inner == 0 {
            self.is_past = true;
            return Flow::Next;
        }
        if flow == Flow::Next && other.is_some_and(|other| can_leave(self, other)) {
            self.because = true;
        }
        flow
    }

    /// Nothing says which way it goes, so both are followed.
    fn either(&mut self, branch: &'b IfStatement<'b>) -> Flow {
        let (at, before) = (branch.span.start, self.known.clone());
        let one = self.maybe(at, 0, |run| run.arm(&branch.consequent));
        self.has_thrown = false;
        let after = std::mem::replace(&mut self.known, before);
        let two = match &branch.alternate {
            Some(other) => self.maybe(at, 1, |run| run.arm(other)),
            None => Flow::Next,
        };
        self.has_thrown = false;
        match (one, two) {
            (Flow::Next, Flow::Next) => self.join(&after),
            (Flow::Next, _) => self.known = after,
            (_, Flow::Next) => {}
            _ => return two,
        }
        Flow::Next
    }

    fn arm(&mut self, statement: &'b oxc_ast::ast::Statement<'b>) -> Flow {
        let was_past = self.is_past;
        let flow = self.statement(statement);
        if self.is_past && !was_past || self.has_thrown {
            Flow::Returned
        } else {
            flow
        }
    }

    pub(super) fn choice(&mut self, choice: &'b ConditionalExpression<'b>) -> Value {
        let test = self.value(&choice.test);
        let at = choice.span.start;
        match test.truth().filter(|_| test.own) {
            Some(is_taken) => {
                let taken = if is_taken {
                    &choice.consequent
                } else {
                    &choice.alternate
                };
                let value = self.because(|run| run.value(taken));
                Value {
                    tells: value.kind == Kind::Unknown,
                    ..self.stands_in(value)
                }
            }
            None => {
                let one = self.maybe(at, 0, |run| run.value(&choice.consequent));
                let two = self.maybe(at, 1, |run| run.value(&choice.alternate));
                one.joined(&two)
            }
        }
    }

    /// An empty value that is given because of the empty one is still the answer of the failed read.
    fn stands_in(&mut self, value: Value) -> Value {
        let own = value.own || matches!(value.kind, Kind::Empty(_));
        Value { own, ..value }
    }

    pub(super) fn logical(&mut self, logical: &'b LogicalExpression<'b>) -> Value {
        let left = self.value(&logical.left);
        let goes_on = match logical.operator {
            LogicalOperator::And => left.truth(),
            LogicalOperator::Or => left.truth().map(|truth| !truth),
            LogicalOperator::Coalesce => (left.kind != Kind::Unknown).then(|| left.is_missing()),
        };
        match goes_on.filter(|_| left.own) {
            Some(false) => left,
            Some(true) if logical.operator == LogicalOperator::And => self.value(&logical.right),
            Some(true) => {
                let value = self.because(|run| run.value(&logical.right));
                self.takes_place(&value);
                self.stands_in(value)
            }
            None => {
                self.maybe(logical.span.start, 0, |run| run.value(&logical.right));
                Value::unknown()
            }
        }
    }

    /// What was made is used in place of what was looked for.
    pub(super) fn takes_place(&mut self, value: &Value) {
        if let Some(event) = value.made.and_then(|made| self.events.get_mut(made))
            && let What::Ran { takes_place, .. } = &mut event.what
        {
            *takes_place = true;
        }
    }

    pub(super) fn not(&mut self, operator: UnaryOperator, argument: &'b Expression<'b>) -> Value {
        let value = self.value(argument);
        match (operator, value.truth()) {
            (UnaryOperator::LogicalNot, Some(truth)) => Value::flag(!truth, value.own),
            (UnaryOperator::Void, _) => Value::empty(Empty::Undefined, false),
            _ => Value::unknown(),
        }
    }

    pub(super) fn compared(&mut self, binary: &'b BinaryExpression<'b>) -> Value {
        let (left, right) = (self.value(&binary.left), self.value(&binary.right));
        let own = left.own || right.own;
        if left.kind == Kind::Unknown && !right.own || right.kind == Kind::Unknown && !left.own {
            return Value::unknown();
        }
        let number = |value: &Value, side: &Expression| match (&value.kind, side.get_inner_expression()) {
            (Kind::Zero, _) => Some(0.0),
            (_, Expression::NumericLiteral(number)) => Some(number.value),
            _ => None,
        };
        if let (Some(one), Some(two)) = (number(&left, &binary.left), number(&right, &binary.right)) {
            return match binary.operator {
                BinaryOperator::Equality | BinaryOperator::StrictEquality => Value::flag(one == two, own),
                BinaryOperator::Inequality | BinaryOperator::StrictInequality => Value::flag(one != two, own),
                BinaryOperator::LessThan => Value::flag(one < two, own),
                BinaryOperator::LessEqualThan => Value::flag(one <= two, own),
                BinaryOperator::GreaterThan => Value::flag(one > two, own),
                BinaryOperator::GreaterEqualThan => Value::flag(one >= two, own),
                _ => Value::unknown(),
            };
        }
        // A place in a list is never below the length of an empty one.
        if binary.operator == BinaryOperator::LessThan && right.own && right.kind == Kind::Zero {
            return Value::flag(false, true);
        }
        let is_loose = matches!(binary.operator, BinaryOperator::Equality | BinaryOperator::Inequality);
        let equal = match (&left.kind, &right.kind) {
            (Kind::Unknown, _) | (_, Kind::Unknown) => return Value::unknown(),
            (Kind::Empty(Empty::List | Empty::Object(_)), _) | (_, Kind::Empty(Empty::List | Empty::Object(_))) => {
                false
            }
            _ if is_loose && left.is_missing() && right.is_missing() => true,
            (one, two) => one == two,
        };
        match binary.operator {
            BinaryOperator::Equality | BinaryOperator::StrictEquality => Value::flag(equal, own),
            BinaryOperator::Inequality | BinaryOperator::StrictInequality => Value::flag(!equal, own),
            _ => Value::unknown(),
        }
    }
}
