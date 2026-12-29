mod calls;
pub mod day;
mod held;
pub mod variable;

use super::names::{self, Said};
use super::place::{Held, Place};
use super::step::is_date;
use crate::typescript::failures::calls::view::{View, argument, literal, member_name, method, view};
use crate::typescript::support::nodes::Nodes;
use day::Day;
use oxc_ast::ast::{Argument, BinaryExpression, Expression, MemberExpression};
use oxc_semantic::{NodeId, SymbolId};
use oxc_syntax::operator::{BinaryOperator, UnaryOperator};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;

const MAX_STEPS: usize = 200_000;
const MAX_DEPTH: usize = 1_500;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Start {
    Unset,
    Today,
    Any,
    First,
    Hidden,
}

#[derive(Clone, Debug)]
pub struct Origin {
    pub start: Start,
    pub param: Option<SymbolId>,
    pub held: Option<Held>,
}

impl Origin {
    pub fn plain(start: Start) -> Origin {
        Origin {
            start,
            param: None,
            held: None,
        }
    }

    pub fn named(name: &str) -> Origin {
        Origin::plain(match names::start(name) {
            Said::First => Start::First,
            Said::Hidden => Start::Hidden,
            Said::Nothing => Start::Any,
        })
    }

    fn or(self, other: Origin) -> Origin {
        let start = match (self.start, other.start) {
            (one, Start::Unset) => one,
            (Start::Unset, other) => other,
            (one, other) if one == other => one,
            (Start::Today, Start::Any) | (Start::Any, Start::Today) => Start::Today,
            _ => Start::Hidden,
        };
        Origin {
            start,
            param: self.param.or(other.param),
            held: self.held.or(other.held),
        }
    }

    fn unseen(self) -> Origin {
        let start = if self.start == Start::Any {
            Start::Hidden
        } else {
            self.start
        };
        Origin { start, ..self }
    }

    fn moved(self) -> Origin {
        let start = if self.start == Start::First {
            Start::Hidden
        } else {
            self.start
        };
        Origin { start, ..self }
    }
}

pub struct Dates<'n, 'b> {
    pub nodes: &'n Nodes<'b>,
    variables: RefCell<HashMap<SymbolId, Origin>>,
    functions: RefCell<HashMap<NodeId, Origin>>,
    steps: Cell<usize>,
    depth: Cell<usize>,
}

impl<'n, 'b> Dates<'n, 'b> {
    pub fn new(nodes: &'n Nodes<'b>) -> Self {
        Dates {
            nodes,
            variables: RefCell::default(),
            functions: RefCell::default(),
            steps: Cell::new(0),
            depth: Cell::new(0),
        }
    }

    pub fn origin(&self, expression: &'b Expression<'b>) -> Origin {
        self.steps.set(self.steps.get() + 1);
        if self.steps.get() > MAX_STEPS || self.depth.get() > MAX_DEPTH {
            return Origin::plain(Start::Hidden);
        }
        self.depth.set(self.depth.get() + 1);
        let found = self.of(expression);
        self.depth.set(self.depth.get() - 1);
        found
    }

    fn of(&self, expression: &'b Expression<'b>) -> Origin {
        match view(expression) {
            View::Name(name) => self.name(name),
            View::Call(call) => self.call(call),
            View::Member(member) => self.member(member),
            View::This => Origin::plain(Start::Hidden),
            View::Other(other) => match other {
                Expression::NewExpression(new) if is_date(self.nodes, &new.callee) => self.date(&new.arguments),
                Expression::TemplateLiteral(template) => self.template(template),
                Expression::StringLiteral(_) => {
                    Origin::plain(literal(other).map_or(Start::Any, |text| day::of_text(&text)))
                }
                Expression::NumericLiteral(number) if number.value == 0.0 => Origin::plain(Start::First),
                Expression::BinaryExpression(sum) => self.sum(sum),
                Expression::UnaryExpression(unary) if unary.operator == UnaryOperator::UnaryPlus => {
                    self.origin(&unary.argument)
                }
                Expression::LogicalExpression(either) => self.origin(&either.left).or(self.origin(&either.right)),
                Expression::ConditionalExpression(either) => {
                    self.origin(&either.consequent).or(self.origin(&either.alternate))
                }
                Expression::AssignmentExpression(set) => self.origin(&set.right),
                Expression::SequenceExpression(all) => all
                    .expressions
                    .last()
                    .map_or(Origin::plain(Start::Hidden), |last| self.origin(last)),
                _ => Origin::plain(Start::Hidden),
            },
        }
    }

    pub fn date(&self, arguments: &'b [Argument<'b>]) -> Origin {
        match arguments {
            [] => Origin::plain(Start::Today),
            [only] => only
                .as_expression()
                .map_or(Origin::plain(Start::Hidden), |value| self.origin(value)),
            [_, _] => Origin::plain(Start::First),
            [_, _, day, ..] => {
                let day = day.as_expression().map_or(Day::Chosen, |day| self.day(day, 0));
                self.on(day)
            }
        }
    }

    fn on(&self, day: Day) -> Origin {
        match day {
            Day::Small => Origin::plain(Start::First),
            Day::Late => Origin::plain(Start::Any),
            Day::Own(origin) => Origin { held: None, ..origin },
            Day::Counted(origin) => Origin {
                held: None,
                ..origin.moved()
            },
            Day::Zero | Day::Before | Day::Chosen => Origin::plain(Start::Hidden),
        }
    }

    fn sum(&self, sum: &'b BinaryExpression<'b>) -> Origin {
        if !matches!(sum.operator, BinaryOperator::Addition | BinaryOperator::Subtraction) {
            return Origin::plain(Start::Hidden);
        }
        if let Some(end) = literal(&sum.right)
            && end.starts_with('-')
        {
            return Origin::plain(if day::is_small_ending(&end) {
                Start::First
            } else {
                Start::Hidden
            });
        }
        if literal(&sum.right).is_some_and(|end| end == "01") && is_cut_to_month(&sum.left) {
            return Origin::plain(Start::First);
        }
        let is_text = literal(&sum.right).is_some();
        let (left, right) = (self.origin(&sum.left), self.origin(&sum.right));
        if is_text {
            return left;
        }
        let has = |start: Start| left.start == start || right.start == start;
        let start = match () {
            () if has(Start::First) => Start::Hidden,
            () if has(Start::Today) => Start::Today,
            () if has(Start::Any) => Start::Any,
            () if has(Start::Unset) => Start::Unset,
            () => Start::Hidden,
        };
        Origin {
            start,
            param: left.param.or(right.param),
            held: None,
        }
    }

    fn member(&self, member: &'b MemberExpression<'b>) -> Origin {
        let Some(name) = member_name(member) else {
            return Origin::plain(Start::Any);
        };
        if let Some(place) = Place::of_member(self.nodes, member)
            && let Some(found) = self.kept(&place, member)
        {
            return found;
        }
        Origin::named(name)
    }
}

fn is_cut_to_month(text: &Expression) -> bool {
    let View::Call(call) = view(text) else { return false };
    matches!(method(call), Some((_, "slice" | "substring")))
        && matches!(argument(call, 1), Some(Expression::NumericLiteral(end)) if end.value == 8.0)
}
