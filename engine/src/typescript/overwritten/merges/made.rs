//! Whether a value is another one unchanged, something made from it, or neither.
use crate::typescript::overwritten::inputs::{Inputs, Part, Path};
use oxc_ast::AstKind;
use oxc_ast::ast::{Argument, ArrayExpression, ArrayExpressionElement, BinaryOperator};
use oxc_ast::ast::{ConditionalExpression, Expression};
use oxc_ast::ast::{LogicalExpression, LogicalOperator, ObjectExpression, ObjectPropertyKind, UnaryOperator};
use oxc_semantic::SymbolId;
use oxc_span::GetSpan;
use std::cell::{Cell, RefCell};

/// Methods that change the value they are called on.
const WRITING: [&str; 8] = ["set", "append", "delete", "push", "unshift", "add", "splice", "assign"];

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Made {
    No,
    /// The value itself, or a choice that falls back from it.
    Same,
    /// A copy with nothing added, which loses nothing until something is written to it.
    Copy,
    /// Merged with something, changed, or meant to win over it.
    Changed,
}

pub struct Sought<'a, 'b> {
    pub inputs: Inputs<'a, 'b>,
    pub path: Path,
    /// Where the earliest code that reads it for the value starts.
    pub from: Cell<u32>,
    followed: RefCell<Vec<SymbolId>>,
}

pub fn empty(expression: &Expression) -> bool {
    match expression.get_inner_expression() {
        Expression::ObjectExpression(object) => object.properties.is_empty(),
        Expression::ArrayExpression(array) => array.elements.is_empty(),
        Expression::StringLiteral(text) => text.value.is_empty(),
        Expression::Identifier(identifier) => identifier.name == "undefined",
        Expression::NullLiteral(_) => true,
        Expression::UnaryExpression(unary) => unary.operator == UnaryOperator::Void,
        _ => false,
    }
}

/// One part of a merge that comes from the value makes it, unless there is nothing to merge it with.
pub fn merged(parts: &[Made]) -> Made {
    match parts.iter().copied().max().unwrap_or(Made::No) {
        Made::Same | Made::Copy if parts.len() > 1 => Made::Changed,
        Made::Same => Made::Copy,
        most => most,
    }
}

impl<'a, 'b> Sought<'a, 'b> {
    pub fn new(inputs: Inputs<'a, 'b>, path: Path, at: u32) -> Self {
        Sought { inputs, path, from: Cell::new(at), followed: RefCell::new(Vec::new()) }
    }

    pub fn of(&self, expression: &'b Expression<'b>) -> Made {
        let inner = expression.get_inner_expression();
        if let Expression::Identifier(identifier) = inner
            && let Some(symbol) = self.inputs.nodes.symbol(identifier)
            && self.inputs.nodes.declarator(symbol).is_some()
        {
            let named = if self.inputs.path(inner).as_ref() == Some(&self.path) { Made::Same } else { Made::No };
            return named.max(self.variable(symbol));
        }
        if self.inputs.path(inner).as_ref() == Some(&self.path) {
            return Made::Same;
        }
        match inner {
            Expression::ObjectExpression(object) => self.object(object),
            Expression::ArrayExpression(array) => self.array(array),
            Expression::LogicalExpression(logical) => self.logical(logical),
            Expression::ConditionalExpression(choice) => self.choice(choice),
            Expression::TemplateLiteral(template) => self.changed_if(template.expressions.iter()),
            Expression::BinaryExpression(binary) if !binary.operator.is_equality() && !binary.operator.is_compare() => {
                let joined = binary.operator != BinaryOperator::In && binary.operator != BinaryOperator::Instanceof;
                if joined { self.changed_if([&binary.left, &binary.right].into_iter()) } else { Made::No }
            }
            Expression::AwaitExpression(wait) => self.of(&wait.argument),
            Expression::CallExpression(call) => self.call(call),
            Expression::ChainExpression(_) => self.chained(inner),
            Expression::NewExpression(made) => self.constructed(made),
            Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_) => self.wrapping(inner),
            _ => Made::No,
        }
    }

    pub fn changed_if(&self, parts: impl Iterator<Item = &'b Expression<'b>>) -> Made {
        let found = parts.map(|part| self.of(part)).any(|made| made != Made::No);
        if found { Made::Changed } else { Made::No }
    }

    /// What a variable of the file holds, from where it is declared and from what is done with it later.
    fn variable(&self, symbol: SymbolId) -> Made {
        if self.followed.borrow().contains(&symbol) {
            return Made::No;
        }
        let Some(declarator) = self.inputs.nodes.declarator(symbol) else { return Made::No };
        if declarator.id.get_binding_identifier().is_none() {
            return Made::No;
        }
        self.followed.borrow_mut().push(symbol);
        self.from.set(self.from.get().min(declarator.span.start));
        let mut made = declarator.init.as_ref().map_or(Made::No, |init| self.of(init));
        let nodes = self.inputs.nodes;
        for used in nodes.uses(symbol) {
            let (above, parent) = nodes.above(used);
            match parent {
                AstKind::AssignmentExpression(assignment)
                    if assignment.left.span() == nodes.semantic.nodes().kind(used).span() =>
                {
                    made = made.max(self.of(&assignment.right));
                }
                AstKind::StaticMemberExpression(member) if made == Made::Copy => {
                    let written = match nodes.above(above).1 {
                        AstKind::CallExpression(_) => WRITING.contains(&member.property.name.as_str()),
                        AstKind::AssignmentExpression(assignment) => assignment.left.span() == member.span,
                        _ => false,
                    };
                    if written {
                        made = Made::Changed;
                    }
                }
                AstKind::ComputedMemberExpression(member) if made == Made::Copy => {
                    let target = nodes.above(above).1;
                    if matches!(target, AstKind::AssignmentExpression(to) if to.left.span() == member.span) {
                        made = Made::Changed;
                    }
                }
                _ => {}
            }
        }
        self.followed.borrow_mut().pop();
        made
    }

    fn object(&self, object: &'b ObjectExpression<'b>) -> Made {
        let parts = object.properties.iter().filter_map(|property| match property {
            ObjectPropertyKind::SpreadProperty(spread) => (!empty(&spread.argument)).then(|| self.of(&spread.argument)),
            // A value that is only put under a key of the object is not merged with the others.
            ObjectPropertyKind::ObjectProperty(property) => {
                let made = self.of(&property.value);
                Some(if made == Made::Changed { made } else { Made::No })
            }
        });
        merged(&parts.collect::<Vec<_>>())
    }

    fn array(&self, array: &'b ArrayExpression<'b>) -> Made {
        let parts = array.elements.iter().map(|element| match element {
            ArrayExpressionElement::SpreadElement(spread) => self.of(&spread.argument),
            other => other.as_expression().map_or(Made::No, |item| self.of(item)),
        });
        merged(&parts.collect::<Vec<_>>())
    }

    /// A value that stands first falls back to the others, and one that stands later has to be beaten by them.
    fn logical(&self, logical: &'b LogicalExpression<'b>) -> Made {
        let (first, second) = (self.of(&logical.left), self.of(&logical.right));
        if logical.operator == LogicalOperator::And {
            return if first == Made::Changed { first } else { second };
        }
        match first {
            Made::No if second != Made::No => Made::Changed,
            _ if second == Made::Changed => Made::Changed,
            _ => first,
        }
    }

    fn choice(&self, choice: &'b ConditionalExpression<'b>) -> Made {
        let (yes, no) = (self.of(&choice.consequent), self.of(&choice.alternate));
        let most = yes.max(no);
        if most == Made::No || most == Made::Changed || yes == no || self.tested(&choice.test) {
            return most;
        }
        let other = if yes == Made::No { &choice.consequent } else { &choice.alternate };
        if empty(other) { most } else { Made::Changed }
    }

    /// The test reads the value, or asks whether it is there.
    fn tested(&self, test: &'b Expression<'b>) -> bool {
        let Some((Part::Name(key), holder)) = self.path.split_last() else { return false };
        let holds = |held: &Expression<'b>| self.inputs.path(held).is_some_and(|path| path == holder);
        let named = |name: &Expression| matches!(name, Expression::StringLiteral(text) if text.value == key.as_str());
        self.inputs.named_in(test.span()).contains(&self.path)
            || self.inputs.nodes.within(test.span()).any(|(_, kind)| match kind {
                AstKind::BinaryExpression(asked) if asked.operator == BinaryOperator::In => {
                    named(&asked.left) && holds(&asked.right)
                }
                AstKind::CallExpression(call) => {
                    let Some(member) = call.callee.as_member_expression() else { return false };
                    let mut arguments = call.arguments.iter().filter_map(Argument::as_expression);
                    match member.static_property_name().and_then(|name| name.as_str()) {
                        Some("hasOwnProperty") => holds(member.object()) && arguments.next().is_some_and(named),
                        Some("hasOwn") => arguments.next().is_some_and(holds) && arguments.next().is_some_and(named),
                        _ => false,
                    }
                }
                _ => false,
            })
    }
}
