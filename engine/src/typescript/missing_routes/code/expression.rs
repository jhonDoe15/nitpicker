use super::lower::Lowering;
use super::{Choice, Expr, Prop};
use oxc_ast::ast::{Argument, ArrayExpressionElement, Expression, IdentifierReference};
use oxc_ast::ast::{ConditionalExpression, ObjectPropertyKind, PropertyKey};
use oxc_span::GetSpan;
use oxc_syntax::operator::{BinaryOperator, LogicalOperator, UnaryOperator};

pub(super) fn key_name(key: &PropertyKey) -> Option<String> {
    match key {
        PropertyKey::StaticIdentifier(name) => Some(name.name.to_string()),
        PropertyKey::StringLiteral(text) => text.value.as_str().map(String::from),
        _ => None,
    }
}

pub(super) fn member(object: Expr, name: &str) -> Expr {
    match object {
        Expr::Import(source, whole) if whole == "*" => Expr::Import(source, name.to_string()),
        object => Expr::Member(Box::new(object), name.to_string()),
    }
}

impl<'b> Lowering<'b> {
    pub(super) fn expression(&mut self, expression: &'b Expression<'b>) -> Expr {
        match expression.get_inner_expression() {
            Expression::StringLiteral(text) => text.value.as_str().map_or(Expr::Unknown, |text| Expr::Str(text.into())),
            Expression::NumericLiteral(number) => Expr::Str(number.value.to_string()),
            Expression::NullLiteral(_) => Expr::Nothing,
            Expression::TemplateLiteral(template) => {
                let mut parts = Vec::new();
                for (at, quasi) in template.quasis.iter().enumerate() {
                    let cooked = quasi.value.cooked.and_then(|cooked| cooked.as_str());
                    parts.push(cooked.map_or(Expr::Unknown, |text| Expr::Str(text.to_string())));
                    parts.extend(template.expressions.get(at).map(|value| self.expression(value)));
                }
                Expr::Join(parts)
            }
            Expression::BinaryExpression(binary) if binary.operator == BinaryOperator::Addition => {
                Expr::Join(vec![self.expression(&binary.left), self.expression(&binary.right)])
            }
            Expression::LogicalExpression(logical) if logical.operator != LogicalOperator::And => Expr::Either(
                Box::new(self.expression(&logical.left)),
                Box::new(self.expression(&logical.right)),
            ),
            Expression::ConditionalExpression(choice) => self.choice(choice),
            Expression::AwaitExpression(wait) => self.expression(&wait.argument),
            Expression::AssignmentExpression(assignment) => self.expression(&assignment.right),
            Expression::Identifier(name) => self.identifier(name),
            Expression::StaticMemberExpression(access) => {
                member(self.expression(&access.object), &access.property.name)
            }
            Expression::ChainExpression(chain) => match chain.expression.as_member_expression() {
                Some(access) => match access.static_property_name().and_then(|name| name.as_str()) {
                    Some(name) => member(self.expression(access.object()), name),
                    None => Expr::Unknown,
                },
                None => Expr::Unknown,
            },
            Expression::CallExpression(call) => {
                let args = self.arguments(&call.arguments);
                match (self.expression(&call.callee), args.first()) {
                    (Expr::Global(name), Some(Expr::Str(source))) if name == "require" => {
                        Expr::Import(source.clone(), "*".to_string())
                    }
                    (callee, _) => Expr::Call(Box::new(callee), args),
                }
            }
            Expression::NewExpression(new) => {
                let callee = self.expression(&new.callee);
                Expr::New(Box::new(callee), self.arguments(&new.arguments))
            }
            Expression::ObjectExpression(object) => Expr::Object(
                object
                    .properties
                    .iter()
                    .map(|property| self.property(property))
                    .collect(),
            ),
            Expression::ArrayExpression(array) => Expr::Array(
                array
                    .elements
                    .iter()
                    .map(|element| match element {
                        ArrayExpressionElement::SpreadElement(spread) => {
                            Expr::Spread(Box::new(self.expression(&spread.argument)))
                        }
                        element => element
                            .as_expression()
                            .map_or(Expr::Unknown, |value| self.expression(value)),
                    })
                    .collect(),
            ),
            Expression::FunctionExpression(function) => self.function_at(function.span),
            Expression::ArrowFunctionExpression(arrow) => self.function_at(arrow.span),
            _ => Expr::Unknown,
        }
    }

    fn choice(&mut self, choice: &'b ConditionalExpression<'b>) -> Expr {
        let mut test = choice.test.get_inner_expression();
        let mut is_negated = false;
        while let Expression::UnaryExpression(unary) = test
            && unary.operator == UnaryOperator::LogicalNot
        {
            (test, is_negated) = (unary.argument.get_inner_expression(), !is_negated);
        }
        let written = self.text(test).to_string();
        let mut asks_absence = false;
        if let Expression::BinaryExpression(binary) = test
            && binary.operator.is_equality()
        {
            let is_absent = |side: &Expression| {
                matches!(side, Expression::NullLiteral(_))
                    || matches!(side, Expression::Identifier(name) if name.name == "undefined")
            };
            let other = match (is_absent(&binary.left), is_absent(&binary.right)) {
                (false, true) => Some(&binary.left),
                (true, false) => Some(&binary.right),
                _ => None,
            };
            if let Some(other) = other {
                use BinaryOperator::{Inequality, StrictInequality};
                is_negated ^= matches!(binary.operator, Inequality | StrictInequality);
                (test, asks_absence) = (other.get_inner_expression(), true);
            }
        }
        let tested = self.expression(test);
        Expr::Choice(Box::new(Choice {
            test: match asks_absence {
                true => format!("{} is absent", self.text(test)),
                false => written,
            },
            is_negated,
            tested,
            asks_absence,
            then: self.expression(&choice.consequent),
            otherwise: self.expression(&choice.alternate),
        }))
    }

    fn property(&mut self, property: &'b ObjectPropertyKind<'b>) -> Prop {
        match property {
            ObjectPropertyKind::SpreadProperty(spread) => Prop::Spread(self.expression(&spread.argument)),
            ObjectPropertyKind::ObjectProperty(property) => match key_name(&property.key) {
                Some(name) => Prop::Pair(name, self.expression(&property.value)),
                None => Prop::Computed,
            },
        }
    }

    pub(super) fn arguments(&mut self, arguments: &'b [Argument<'b>]) -> Vec<Expr> {
        arguments
            .iter()
            .map(|argument| match argument {
                Argument::SpreadElement(spread) => Expr::Spread(Box::new(self.expression(&spread.argument))),
                argument => argument
                    .as_expression()
                    .map_or(Expr::Unknown, |value| self.expression(value)),
            })
            .collect()
    }

    pub(super) fn function_at(&self, span: oxc_span::Span) -> Expr {
        let found = self
            .nodes
            .within(span)
            .find(|(id, kind)| kind.span() == span && self.functions.contains_key(id));
        found.map_or(Expr::Unknown, |(id, _)| Expr::Function(self.functions[&id]))
    }

    pub(super) fn identifier(&mut self, name: &IdentifierReference<'b>) -> Expr {
        match self.nodes.symbol(name) {
            Some(symbol) => self.symbol(symbol),
            None if name.name == "undefined" => Expr::Nothing,
            None => Expr::Global(name.name.to_string()),
        }
    }
}
