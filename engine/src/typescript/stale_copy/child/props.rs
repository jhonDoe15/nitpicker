//! The props of a component, and the expressions that copy one.
use super::declarators;
use crate::typescript::row_fetches::find::Callable;
use crate::typescript::support::nodes::Nodes;
use oxc_ast::ast::{
    Argument, ArrayExpressionElement, BindingPattern, ChainElement, Expression, ObjectPattern, ObjectPropertyKind,
    PropertyKey, Statement,
};
use oxc_semantic::SymbolId;
use oxc_span::Span;
use oxc_syntax::operator::LogicalOperator;

pub struct Props<'n, 'b> {
    nodes: &'n Nodes<'b>,
    named: Vec<(SymbolId, String)>,
    whole: Option<SymbolId>,
}

impl<'b> Props<'_, 'b> {
    fn take(&mut self, pattern: &ObjectPattern) {
        for property in &pattern.properties {
            let PropertyKey::StaticIdentifier(key) = &property.key else {
                continue;
            };
            let target = match &property.value {
                BindingPattern::AssignmentPattern(assignment) => &assignment.left,
                other => other,
            };
            if let Some(symbol) = target.get_binding_identifier().and_then(|name| name.symbol_id.get()) {
                self.named.push((symbol, key.name.to_string()));
            }
        }
    }

    pub fn of(
        nodes: &'b Nodes<'b>,
        callable: Callable<'b, 'b>,
        statements: &'b [Statement<'b>],
    ) -> Option<Props<'b, 'b>> {
        let mut props = Props {
            nodes,
            named: Vec::new(),
            whole: None,
        };
        match &callable.params.items.first()?.pattern {
            BindingPattern::ObjectPattern(pattern) => props.take(pattern),
            BindingPattern::BindingIdentifier(name) => props.whole = name.symbol_id.get(),
            _ => return None,
        }
        for declarator in declarators(statements) {
            let (BindingPattern::ObjectPattern(pattern), Some(init)) = (&declarator.id, &declarator.init) else {
                continue;
            };
            let whole = matches!(init.get_inner_expression(), Expression::Identifier(name)
                if props.whole.is_some() && nodes.symbol(name) == props.whole);
            if whole {
                props.take(pattern);
            }
        }
        Some(props)
    }

    /// The prop whose own value, or a member of it, the expression is.
    pub fn copied(&self, expression: &Expression<'b>) -> Option<String> {
        match expression.get_inner_expression() {
            Expression::Identifier(name) => {
                let symbol = self.nodes.symbol(name)?;
                self.named
                    .iter()
                    .find(|(known, _)| *known == symbol)
                    .map(|(_, prop)| prop.clone())
            }
            Expression::StaticMemberExpression(member) => self.member(&member.object, member.property.name.as_str()),
            Expression::ChainExpression(chain) => match &chain.expression {
                ChainElement::StaticMemberExpression(member) => {
                    self.member(&member.object, member.property.name.as_str())
                }
                _ => None,
            },
            Expression::LogicalExpression(logical) if logical.operator != LogicalOperator::And => {
                self.copied(&logical.left)
            }
            Expression::CallExpression(call) => {
                let converted = matches!(&call.callee, Expression::Identifier(name)
                    if matches!(name.name.as_str(), "String" | "Number" | "structuredClone"));
                call.arguments
                    .first()
                    .and_then(Argument::as_expression)
                    .filter(|_| converted)
                    .and_then(|of| self.copied(of))
            }
            Expression::ArrayExpression(array) => match array.elements.as_slice() {
                [ArrayExpressionElement::SpreadElement(spread)] => self.copied(&spread.argument),
                _ => None,
            },
            Expression::ConditionalExpression(choice) => self
                .copied(&choice.consequent)
                .or_else(|| self.copied(&choice.alternate)),
            Expression::ObjectExpression(object) => object.properties.iter().find_map(|property| match property {
                ObjectPropertyKind::SpreadProperty(spread) => self.copied(&spread.argument),
                ObjectPropertyKind::ObjectProperty(property) => self.copied(&property.value),
            }),
            _ => None,
        }
    }

    fn member(&self, object: &Expression<'b>, name: &str) -> Option<String> {
        let whole = matches!(object.get_inner_expression(), Expression::Identifier(owner)
            if self.whole.is_some() && self.nodes.symbol(owner) == self.whole);
        if whole {
            Some(name.to_string())
        } else {
            self.copied(object)
        }
    }

    /// The code reads the prop.
    pub fn reads(&self, region: Span, prop: &str) -> bool {
        self.nodes.names(region).any(|symbol| {
            self.whole == Some(symbol) || self.named.iter().any(|(known, name)| *known == symbol && name == prop)
        })
    }
}
