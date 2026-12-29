use super::{SetDay, Walk};
use crate::typescript::failures::calls::view::{argument, method};
use crate::typescript::skipped_month::names;
use crate::typescript::skipped_month::place::Place;
use crate::typescript::skipped_month::step::{is_date, is_utc_date, month_of};
use oxc_ast::AstKind;
use oxc_ast::ast::{Argument, BinaryExpression, CallExpression, Expression};
use oxc_semantic::NodeId;
use oxc_span::{GetSpan, Span};
use oxc_syntax::operator::BinaryOperator;

const DEPTH: usize = 4;
const SETS: [&str; 6] = [
    "setMonth",
    "setUTCMonth",
    "setFullYear",
    "setUTCFullYear",
    "setDate",
    "setUTCDate",
];

impl<'b> Walk<'_, '_, 'b> {
    pub fn day_read(&mut self, call: NodeId) {
        if self.is_compared(call, 0) {
            self.after.corrected = true;
        } else if !self.is_in_set(call) {
            self.after.day = true;
        }
    }

    pub fn month_read(&mut self, call: NodeId) {
        let mut at = call;
        loop {
            let (above, kind) = self.dates.nodes.above(at);
            match kind {
                AstKind::BinaryExpression(sum) if sum.operator.is_arithmetic() => at = above,
                AstKind::BinaryExpression(comparison) => return self.month_compared(above, comparison, at),
                AstKind::VariableDeclarator(variable) => {
                    let symbol = variable
                        .id
                        .get_binding_identifier()
                        .and_then(|name| name.symbol_id.get());
                    let uses: Vec<NodeId> = symbol
                        .map(|symbol| self.dates.nodes.uses(symbol).collect())
                        .unwrap_or_default();
                    for used in uses {
                        if let (id, AstKind::BinaryExpression(comparison)) = self.dates.nodes.above(used)
                            && !comparison.operator.is_arithmetic()
                        {
                            self.month_compared(id, comparison, used);
                        }
                    }
                    self.after.weak = true;
                    return;
                }
                AstKind::CallExpression(set) if method(set).is_some_and(|(_, name)| SETS.contains(&name)) => return,
                AstKind::CallExpression(made) if is_utc_date(self.dates.nodes, made) => {
                    return self.remade(&made.arguments);
                }
                AstKind::NewExpression(new) if is_date(self.dates.nodes, &new.callee) => {
                    return self.remade(&new.arguments);
                }
                _ => {
                    self.after.weak = true;
                    return;
                }
            }
        }
    }

    fn remade(&mut self, arguments: &'b [Argument<'b>]) {
        let day = arguments.get(2).and_then(Argument::as_expression);
        let is_same_day = day.is_some_and(|day| {
            self.dates.nodes.within(day.span()).any(|(_, kind)| match kind {
                AstKind::CallExpression(call) => {
                    method(call).is_some_and(|(_, name)| name == "getDate" || name == "getUTCDate")
                }
                _ => false,
            })
        });
        self.after.strong |= !is_same_day;
    }

    fn is_in_set(&self, call: NodeId) -> bool {
        self.dates
            .nodes
            .semantic
            .nodes()
            .ancestor_kinds(call)
            .take_while(|kind| !kind.is_statement())
            .any(|kind| {
                matches!(kind, AstKind::CallExpression(set)
                if method(set).is_some_and(|(_, name)| SETS.contains(&name)))
            })
    }

    fn is_compared(&self, id: NodeId, depth: usize) -> bool {
        let (above, kind) = self.dates.nodes.above(id);
        match kind {
            AstKind::BinaryExpression(sum) if sum.operator.is_arithmetic() => self.is_compared(above, depth),
            AstKind::BinaryExpression(_) => true,
            AstKind::VariableDeclarator(variable) if depth < DEPTH => {
                let symbol = variable
                    .id
                    .get_binding_identifier()
                    .and_then(|name| name.symbol_id.get());
                symbol.is_some_and(|symbol| {
                    self.dates
                        .nodes
                        .uses(symbol)
                        .any(|used| self.is_compared(used, depth + 1))
                })
            }
            _ => false,
        }
    }

    fn month_compared(&mut self, id: NodeId, comparison: &'b BinaryExpression<'b>, read: NodeId) {
        let here = self.dates.nodes.semantic.nodes().kind(read).span();
        let other = if comparison.left.span().contains_inclusive(here) {
            &comparison.right
        } else {
            &comparison.left
        };
        if self.corrects(id) || self.is_expected(other, 0) {
            self.after.corrected = true;
        } else {
            self.after.weak = true;
        }
    }

    fn corrects(&self, id: NodeId) -> bool {
        let inside = self.dates.nodes.semantic.nodes().kind(id).span();
        let guarded = self.dates.nodes.semantic.nodes().ancestor_kinds(id).find_map(|kind| {
            let (test, body): (Span, Span) = match kind {
                AstKind::IfStatement(branch) => (branch.test.span(), branch.span),
                AstKind::WhileStatement(found) => (found.test.span(), found.span),
                AstKind::DoWhileStatement(found) => (found.test.span(), found.span),
                AstKind::ConditionalExpression(either) => (either.test.span(), either.span),
                AstKind::LogicalExpression(both) => (both.left.span(), both.span),
                _ => return None,
            };
            test.contains_inclusive(inside).then_some(body)
        });
        let Some(body) = guarded else { return false };
        let Some(place) = &self.place else { return false };
        self.dates.nodes.within(body).any(|(_, kind)| match kind {
            AstKind::CallExpression(call) => method(call).is_some_and(|(object, name)| {
                (name == "setDate" || name == "setUTCDate")
                    && Place::of(self.dates.nodes, object).as_ref() == Some(place)
            }),
            _ => false,
        }) && !self.steps_in(body)
    }

    fn steps_in(&self, body: Span) -> bool {
        self.step.is_some_and(|(_, step)| body.contains_inclusive(step))
    }

    fn is_expected(&self, value: &'b Expression<'b>, depth: usize) -> bool {
        match value.get_inner_expression() {
            Expression::Identifier(name) => {
                names::is_expected(name.name.as_str())
                    || depth < DEPTH
                        && self
                            .dates
                            .nodes
                            .initializer(name)
                            .is_some_and(|value| self.is_expected(value, depth + 1))
            }
            Expression::BinaryExpression(sum) => {
                sum.operator == BinaryOperator::Remainder
                    || self.is_expected(&sum.left, depth)
                    || self.is_expected(&sum.right, depth)
            }
            other => {
                let before = self.step.is_some_and(|(_, step)| other.span().end <= step.start);
                before && month_of(other).is_some()
            }
        }
    }

    pub fn day_set(&mut self, id: NodeId, call: &'b CallExpression<'b>, index: usize) {
        if let Some(day) = argument(call, index) {
            self.after.sets.push(SetDay {
                id,
                span: call.span,
                day,
                alone: index == 0,
            });
        }
    }
}
