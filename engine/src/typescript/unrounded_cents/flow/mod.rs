mod call;
mod field;
mod function;

use crate::typescript::unrounded_cents::known::client::callee;

use super::known::Known;
use super::known::schema::key_name;
use super::product::Product;
use super::value::{Values, names};
use crate::typescript::support::nodes::Nodes;
use oxc_ast::AstKind;
use oxc_ast::ast::{AssignmentTarget, Expression};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::{GetSpan, Span};
use oxc_syntax::operator::{AssignmentOperator, BinaryOperator, UnaryOperator};
use std::cell::Cell;
use std::collections::{HashMap, HashSet};

#[derive(PartialEq)]
pub enum Way {
    Down,
    Up,
    Big,
    Sent(&'static str),
    Kept,
    Compared,
}

pub struct Sink {
    pub way: Way,
    pub span: Span,
    pub inner: Option<Span>,
    pub cents: bool,
    pub paid: bool,
}

#[derive(Default)]
pub struct Walk {
    pub sinks: Vec<Sink>,
    pub rounded: bool,
    divided: bool,
    probing: bool,
    entered: HashMap<NodeId, NodeId>,
    given: HashSet<NodeId>,
    seen: HashSet<NodeId>,
    followed: HashSet<SymbolId>,
}

impl Walk {
    pub fn add(&mut self, way: Way, span: Span) {
        let paid = matches!(way, Way::Sent(_));
        self.sinks.push(Sink {
            way,
            span,
            inner: None,
            cents: false,
            paid,
        });
    }
}

const PRODUCT_STEPS: usize = 20_000;
const FILE_STEPS: usize = 1_000_000;

pub struct Flow<'n, 'b> {
    pub nodes: &'n Nodes<'b>,
    pub known: &'n Known,
    steps: Cell<usize>,
    spent: Cell<usize>,
}

fn is_zero(expression: &Expression) -> bool {
    matches!(expression.without_parentheses(), Expression::NumericLiteral(number) if number.value == 0.0)
}

impl<'n, 'b> Flow<'n, 'b> {
    pub fn new(nodes: &'n Nodes<'b>, known: &'n Known) -> Self {
        Flow {
            nodes,
            known,
            steps: Cell::new(0),
            spent: Cell::new(0),
        }
    }

    fn is_spent(&self) -> bool {
        self.steps.get() > PRODUCT_STEPS || self.spent.get() > FILE_STEPS
    }

    pub fn sinks(&self, product: &Product<'b>) -> Vec<Sink> {
        self.steps.set(0);
        let mut walk = Walk::default();
        match product.in_place {
            Some(AssignmentTarget::AssignmentTargetIdentifier(target)) => {
                if let Some(symbol) = self.nodes.symbol(target) {
                    self.variable(&mut walk, symbol, Some(product.span.end));
                }
            }
            Some(target) => self.assigned(&mut walk, product.id, target),
            None => self.up(&mut walk, product.id),
        }
        if self.is_spent() {
            return Vec::new();
        }
        walk.sinks
    }

    pub fn variable(&self, walk: &mut Walk, symbol: SymbolId, after: Option<u32>) {
        if !walk.followed.insert(symbol) {
            return;
        }
        let uses: Vec<NodeId> = self.nodes.uses(symbol).collect();
        let rounded = uses.iter().filter_map(|used| self.rounded_back(*used, symbol)).min();
        for used in uses {
            let span = self.nodes.semantic.nodes().kind(used).span();
            if rounded.is_some_and(|at| span.start >= at) {
                walk.rounded = true;
            } else if after.is_none_or(|end| span.start >= end) {
                self.up(walk, used);
            }
        }
    }

    fn rounded_back(&self, used: NodeId, symbol: SymbolId) -> Option<u32> {
        let (call, above) = self.nodes.above(used);
        let AstKind::CallExpression(found) = above else {
            return None;
        };
        if callee(&found.callee) != Some((Some("Math"), "round")) {
            return None;
        }
        let (_, AstKind::AssignmentExpression(assignment)) = self.nodes.above(call) else {
            return None;
        };
        let AssignmentTarget::AssignmentTargetIdentifier(name) = &assignment.left else {
            return None;
        };
        (self.nodes.symbol(name) == Some(symbol)).then_some(found.span.start)
    }

    fn assigned(&self, walk: &mut Walk, id: NodeId, target: &AssignmentTarget<'b>) {
        match target {
            AssignmentTarget::AssignmentTargetIdentifier(name) => {
                if let Some(symbol) = self.nodes.symbol(name) {
                    self.variable(walk, symbol, None);
                }
            }
            AssignmentTarget::StaticMemberExpression(member) => {
                let object = match member.object.without_parentheses() {
                    Expression::Identifier(object) => self.nodes.symbol(object),
                    _ => None,
                };
                self.property(walk, id, member.property.name.as_str(), object);
            }
            _ => {}
        }
    }

    pub fn up(&self, walk: &mut Walk, id: NodeId) {
        self.steps.set(self.steps.get() + 1);
        self.spent.set(self.spent.get() + 1);
        if !self.is_spent() && walk.seen.insert(id) {
            self.parent(walk, id);
        }
    }

    fn parent(&self, walk: &mut Walk, id: NodeId) {
        let here = self.nodes.semantic.nodes().kind(id).span();
        let (above_id, above) = self.nodes.above(id);
        match above {
            AstKind::BinaryExpression(binary) => {
                let is_left = binary.left.span().start <= here.start && here.end <= binary.left.span().end;
                let other = if is_left { &binary.right } else { &binary.left };
                match binary.operator {
                    BinaryOperator::Addition if self.is_small(other) => walk.rounded = true,
                    BinaryOperator::Subtraction if is_left && self.is_small(other) && self.is_ceiled(above_id) => {
                        walk.rounded = true;
                    }
                    BinaryOperator::Division if is_left && !self.is_back(other) => {
                        let before = std::mem::replace(&mut walk.divided, true);
                        self.up(walk, above_id);
                        walk.divided = before;
                    }
                    BinaryOperator::Addition | BinaryOperator::Subtraction | BinaryOperator::Multiplication => {
                        self.up(walk, above_id);
                    }
                    BinaryOperator::BitwiseOR | BinaryOperator::ShiftRight if is_left && is_zero(other) => {
                        self.cut(walk, above_id, Way::Down, above.span(), here);
                    }
                    operator if operator.is_equality() && Self::is_paid(other) => walk.add(Way::Compared, here),
                    _ => {}
                }
            }
            AstKind::UnaryExpression(unary) => match unary.operator {
                UnaryOperator::BitwiseNot => {
                    let (outer_id, kind) = self.nodes.above(above_id);
                    if matches!(kind, AstKind::UnaryExpression(outer) if outer.operator == UnaryOperator::BitwiseNot) {
                        self.cut(walk, outer_id, Way::Down, kind.span(), here);
                    }
                }
                UnaryOperator::UnaryNegation | UnaryOperator::UnaryPlus => self.up(walk, above_id),
                _ => {}
            },
            AstKind::AssignmentExpression(assignment) => {
                if matches!(
                    assignment.operator,
                    AssignmentOperator::Assign | AssignmentOperator::Addition
                ) {
                    self.assigned(walk, above_id, &assignment.left);
                }
            }
            AstKind::VariableDeclarator(declarator) => {
                let name = declarator.id.get_binding_identifier();
                if let Some(symbol) = name.and_then(|name| name.symbol_id.get()) {
                    self.variable(walk, symbol, None);
                }
            }
            AstKind::ConditionalExpression(conditional) => {
                if conditional.test.span() != here {
                    self.up(walk, above_id);
                }
            }
            AstKind::LogicalExpression(_)
            | AstKind::ArrayExpression(_)
            | AstKind::SpreadElement(_)
            | AstKind::AwaitExpression(_) => self.up(walk, above_id),
            AstKind::ObjectProperty(property) => {
                if let Some(name) = key_name(&property.key) {
                    self.property(walk, above_id, &name, None);
                }
            }
            AstKind::JSXExpressionContainer(_) => self.attribute(walk, above_id, here),
            AstKind::CallExpression(call) => self.call(walk, above_id, call, here),
            AstKind::NewExpression(made) => self.made(walk, above_id, made),
            AstKind::StaticMemberExpression(member) => self.member(walk, above_id, member),
            AstKind::ReturnStatement(_) => self.returned(walk, above_id, here),
            AstKind::ArrowFunctionExpression(_) => self.body(walk, above_id, here),
            AstKind::ExpressionStatement(_) => self.statement(walk, above_id, here),
            _ => {}
        }
    }

    fn is_small(&self, expression: &Expression) -> bool {
        let written = match expression.without_parentheses() {
            Expression::Identifier(name) => self.nodes.initializer(name),
            other => Some(other),
        };
        matches!(written, Some(Expression::NumericLiteral(number)) if number.value > 0.0 && number.value < 1.0)
    }

    fn is_ceiled(&self, id: NodeId) -> bool {
        matches!(self.nodes.above(id).1, AstKind::CallExpression(call)
            if callee(&call.callee) == Some((Some("Math"), "ceil")))
    }

    fn is_back(&self, divisor: &Expression) -> bool {
        let hundred = Values {
            nodes: self.nodes,
            known: self.known,
        }
        .is_hundred(divisor);
        let name = match divisor.without_parentheses() {
            Expression::Identifier(name) => Some(name.name.as_str()),
            Expression::StaticMemberExpression(member) => Some(member.property.name.as_str()),
            _ => None,
        };
        hundred || name.is_some_and(names::is_priced)
    }
}
