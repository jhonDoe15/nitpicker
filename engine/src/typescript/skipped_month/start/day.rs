use super::{Dates, Origin, Start};
use crate::typescript::failures::calls::view::{View, argument, method, view};
use crate::typescript::skipped_month::step::day_of;
use oxc_ast::ast::{BinaryExpression, Expression, TemplateLiteral};
use oxc_span::GetSpan;
use oxc_syntax::operator::{BinaryOperator, UnaryOperator};

const DEPTH: usize = 4;

pub enum Day {
    Small,
    Zero,
    Late,
    Own(Origin),
    Counted(Origin),
    Chosen,
    Before,
}

fn is_small(number: f64) -> bool {
    (1.0..=28.0).contains(&number)
}

pub fn is_small_ending(text: &str) -> bool {
    let date = text.split(['T', ' ']).next().unwrap_or_default();
    let day = date.rsplit(['-', '/']).next().unwrap_or_default();
    date.contains(['-', '/']) && day.len() <= 2 && day.parse().is_ok_and(is_small)
}

pub fn of_text(text: &str) -> Start {
    let parts: Vec<&str> = text.split('T').next().unwrap_or_default().split('-').collect();
    match parts.as_slice() {
        [year, _] | [year] if year.len() == 4 && year.parse::<u32>().is_ok() => Start::First,
        [_, _, _] if is_small_ending(text) => Start::First,
        _ => Start::Any,
    }
}

impl<'b> Dates<'_, 'b> {
    pub fn day(&self, expression: &'b Expression<'b>, depth: usize) -> Day {
        if let Some(call) = day_of(expression)
            && let Some((base, _)) = method(call)
        {
            return Day::Own(self.origin(base));
        }
        match view(expression) {
            View::Name(name) if depth < DEPTH => match self.nodes.initializer(name) {
                Some(value) => self.day(value, depth + 1),
                None => Day::Chosen,
            },
            View::Call(call) => match method(call) {
                Some((_, "min")) => {
                    let small = |index| argument(call, index).is_some_and(|each| self.is_capped(each, depth));
                    if (0..call.arguments.len()).any(small) {
                        Day::Small
                    } else {
                        Day::Chosen
                    }
                }
                Some((_, "max")) if self.is_capped(expression, depth) => Day::Small,
                _ => Day::Chosen,
            },
            View::Other(Expression::NumericLiteral(number)) => match number.value {
                0.0 => Day::Zero,
                value if is_small(value) => Day::Small,
                value if (29.0..=31.0).contains(&value) => Day::Late,
                _ => Day::Chosen,
            },
            View::Other(Expression::UnaryExpression(unary)) if unary.operator == UnaryOperator::UnaryNegation => {
                Day::Before
            }
            View::Other(Expression::ConditionalExpression(_)) if self.is_capped(expression, depth) => Day::Small,
            View::Other(Expression::BinaryExpression(sum)) => self.counted(sum, depth),
            _ => Day::Chosen,
        }
    }

    fn counted(&self, sum: &'b BinaryExpression<'b>, depth: usize) -> Day {
        if !matches!(sum.operator, BinaryOperator::Addition | BinaryOperator::Subtraction) || depth >= DEPTH {
            return Day::Chosen;
        }
        match (self.day(&sum.left, depth + 1), self.day(&sum.right, depth + 1)) {
            (Day::Own(origin) | Day::Counted(origin), _) => Day::Counted(origin),
            (_, Day::Own(origin) | Day::Counted(origin)) => Day::Counted(origin),
            _ => Day::Chosen,
        }
    }

    fn is_capped(&self, expression: &'b Expression<'b>, depth: usize) -> bool {
        if depth >= DEPTH {
            return false;
        }
        match view(expression) {
            View::Other(Expression::ConditionalExpression(either)) => {
                self.is_capped(&either.consequent, depth + 1) && self.is_capped(&either.alternate, depth + 1)
            }
            View::Call(call) if matches!(method(call), Some((_, "max"))) => {
                let all = |index| argument(call, index).is_some_and(|each| self.is_capped(each, depth + 1));
                !call.arguments.is_empty() && (0..call.arguments.len()).all(all)
            }
            _ => matches!(self.day(expression, depth + 1), Day::Small),
        }
    }

    pub fn template(&self, template: &'b TemplateLiteral<'b>) -> Origin {
        let last = template
            .quasis
            .last()
            .and_then(|part| part.value.cooked.as_ref()?.as_str())
            .unwrap_or_default();
        match template.expressions.as_slice() {
            [] => Origin::plain(of_text(last)),
            _ if last.starts_with('-') && is_small_ending(last) => Origin::plain(Start::First),
            [only] if only.span().start == template.span.start + 3 && !last.starts_with('-') => self.origin(only),
            _ => Origin::plain(Start::Hidden),
        }
    }
}
