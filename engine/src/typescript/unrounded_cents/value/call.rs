use crate::typescript::unrounded_cents::known::schema::key_name;
use super::names::{self, Kind};
use super::{Value, Values};
use crate::typescript::unrounded_cents::flow::callee;
use oxc_ast::AstKind;
use oxc_ast::ast::{
    Argument, ArrayExpressionElement, CallExpression, Expression, IdentifierReference, ObjectPropertyKind,
    StaticMemberExpression, TSType,
};
use oxc_span::GetSpan;

const SAME: [&str; 8] = ["Number", "parseFloat", "String", "abs", "toNumber", "toString", "toFixed", "valueOf"];
const WHOLE: [&str; 5] = ["round", "floor", "ceil", "trunc", "parseInt"];

impl<'b> Values<'_, 'b> {
    pub fn called(&self, call: &'b CallExpression<'b>, depth: usize) -> Value {
        let mut value = Value::default();
        let Some((object, name)) = callee(&call.callee) else { return value };
        let first = call.arguments.first().and_then(Argument::as_expression);
        let receiver = match &call.callee {
            Expression::StaticMemberExpression(member) => Some(&member.object),
            _ => None,
        };
        let inner = match (object, name) {
            (None | Some("Math" | "Number"), _) if WHOLE.contains(&name) => {
                value = first.map(|first| self.of(first, depth + 1)).unwrap_or_default();
                value.whole = true;
                return value;
            }
            (None | Some("Math" | "Number"), _) if SAME.contains(&name) => first,
            (Some(_), "toNumber" | "toString" | "valueOf" | "toFixed") => receiver,
            (Some(_), "get") => {
                if let Some(Expression::StringLiteral(key)) = first {
                    value.named(key.value.as_str().unwrap_or_default());
                }
                return value;
            }
            _ => None,
        };
        if let Some(inner) = inner {
            return self.of(inner, depth + 1);
        }
        if let Expression::NewExpression(made) = call.callee.without_parentheses() {
            let first = made.arguments.first().and_then(Argument::as_expression);
            return first.map(|first| self.of(first, depth + 1)).unwrap_or_default();
        }
        match names::kind(name) {
            Kind::Money => value.money = true,
            Kind::Cents | Kind::Count => value.whole = true,
            _ => value.silent = true,
        }
        value
    }

    pub fn member(&self, member: &'b StaticMemberExpression<'b>, depth: usize) -> Value {
        let name = member.property.name.as_str();
        let object = member.object.without_parentheses();
        let owner = match object {
            Expression::Identifier(owner) => Some(owner.name.as_str()),
            Expression::StaticMemberExpression(owner) => Some(owner.property.name.as_str()),
            _ => None,
        };
        let mut value = Value::default();
        value.named(name);
        value.owned = owner.is_some_and(names::is_owner);
        value.silent |= owner.is_some_and(|owner| matches!(names::kind(owner), Kind::Small));
        value.whole |= self.known.is_whole(owner, name);
        if let Expression::Identifier(owner) = object {
            value.whole |= self.is_stripe(owner);
            value.whole |= self.entry(owner, Some(name)).is_some_and(|all| {
                value.constants = Some(all);
                false
            });
        }
        if let Expression::CallExpression(call) = object {
            value.silent |= self.called(call, depth + 1).whole;
        }
        value
    }

    pub fn element(&self, object: &'b Expression<'b>, depth: usize) -> Value {
        let mut value = self.of(object, depth + 1);
        if let Expression::Identifier(object) = object.without_parentheses() {
            value.constants = self.entry(object, None);
        }
        value.whole = false;
        value
    }

    fn is_stripe(&self, name: &IdentifierReference) -> bool {
        let annotated = self.nodes.symbol(name).and_then(|symbol| match self.nodes.declaration(symbol) {
            AstKind::FormalParameter(parameter) => parameter.type_annotation.as_deref(),
            AstKind::VariableDeclarator(declarator) => declarator.type_annotation.as_deref(),
            _ => None,
        });
        annotated.is_some_and(|annotation| {
            matches!(&annotation.type_annotation, TSType::TSTypeReference(found)
                if self.nodes.text(found.type_name.span()).starts_with("Stripe."))
        })
    }

    fn entry(&self, name: &'b IdentifierReference<'b>, key: Option<&str>) -> Option<Vec<f64>> {
        match self.nodes.initializer(name)?.get_inner_expression() {
            Expression::ObjectExpression(object) => object
                .properties
                .iter()
                .filter_map(|property| match property {
                    ObjectPropertyKind::ObjectProperty(property) => {
                        let wanted = key.is_none_or(|key| key_name(&property.key).is_some_and(|n| n == key));
                        wanted.then(|| number(&property.value))
                    }
                    ObjectPropertyKind::SpreadProperty(_) => Some(None),
                })
                .collect(),
            Expression::ArrayExpression(array) if key.is_none() => numbers(&array.elements),
            _ => None,
        }
    }

    pub fn listed(&self, name: &IdentifierReference) -> Option<Vec<f64>> {
        let symbol = self.nodes.symbol(name)?;
        let declaration = self.nodes.semantic.scoping().symbol_declaration(symbol);
        if !matches!(self.nodes.declaration(symbol), AstKind::FormalParameter(_)) {
            return None;
        }
        let function = self.nodes.function(declaration)?;
        let (_, AstKind::CallExpression(call)) = self.nodes.above(function) else { return None };
        let Expression::StaticMemberExpression(member) = &call.callee else { return None };
        match member.object.without_parentheses() {
            Expression::ArrayExpression(array) => numbers(&array.elements),
            _ => None,
        }
    }
}

fn number(expression: &Expression) -> Option<f64> {
    match expression.without_parentheses() {
        Expression::NumericLiteral(number) => Some(number.value),
        _ => None,
    }
}

fn numbers(elements: &[ArrayExpressionElement]) -> Option<Vec<f64>> {
    elements.iter().map(|element| element.as_expression().and_then(number)).collect()
}
