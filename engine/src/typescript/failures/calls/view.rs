//! An expression without the parts that do not change its value: parentheses, type assertions, `await`, chains.
use oxc_ast::ast::{
    Argument, CallExpression, ChainElement, Expression, IdentifierReference, MemberExpression, ObjectExpression,
    ObjectPropertyKind,
};

pub enum View<'b> {
    Call(&'b CallExpression<'b>),
    Member(&'b MemberExpression<'b>),
    Name(&'b IdentifierReference<'b>),
    This,
    Other(&'b Expression<'b>),
}

pub fn view<'b>(expression: &'b Expression<'b>) -> View<'b> {
    let inner = expression.get_inner_expression();
    match inner {
        Expression::AwaitExpression(awaited) => view(&awaited.argument),
        Expression::CallExpression(call) => View::Call(call),
        Expression::Identifier(name) => View::Name(name),
        Expression::ThisExpression(_) => View::This,
        Expression::ChainExpression(chain) => match &chain.expression {
            ChainElement::CallExpression(call) => View::Call(call),
            ChainElement::TSNonNullExpression(inner) => view(&inner.expression),
            element => element.as_member_expression().map_or(View::Other(inner), View::Member),
        },
        _ => inner.as_member_expression().map_or(View::Other(inner), View::Member),
    }
}

pub fn member_name<'b>(member: &'b MemberExpression<'b>) -> Option<&'b str> {
    match member {
        MemberExpression::StaticMemberExpression(member) => Some(member.property.name.as_str()),
        MemberExpression::PrivateFieldExpression(member) => Some(member.field.name.as_str()),
        MemberExpression::ComputedMemberExpression(member) => match &member.expression {
            Expression::StringLiteral(text) => text.value.as_str(),
            _ => None,
        },
    }
}

/// The method that is called and what it is called on.
pub fn method<'b>(call: &'b CallExpression<'b>) -> Option<(&'b Expression<'b>, &'b str)> {
    match view(&call.callee) {
        View::Member(member) => Some((member.object(), member_name(member)?)),
        _ => None,
    }
}

pub fn argument<'b>(call: &'b CallExpression<'b>, index: usize) -> Option<&'b Expression<'b>> {
    call.arguments.get(index).and_then(Argument::as_expression)
}

/// The text of a string, or the parts of a template that are written out.
pub fn literal(expression: &Expression) -> Option<String> {
    match expression.get_inner_expression() {
        Expression::StringLiteral(text) => text.value.as_str().map(str::to_string),
        Expression::TemplateLiteral(template) => {
            let parts = template
                .quasis
                .iter()
                .filter_map(|part| part.value.cooked.as_ref()?.as_str());
            Some(parts.collect::<Vec<_>>().join(" "))
        }
        Expression::TaggedTemplateExpression(tagged) => {
            let parts = tagged.quasi.quasis.iter().map(|part| part.value.raw.as_str());
            Some(parts.collect::<Vec<_>>().join(" "))
        }
        _ => None,
    }
}

pub fn property<'b>(object: &'b ObjectExpression<'b>, name: &str) -> Option<&'b Expression<'b>> {
    object.properties.iter().find_map(|property| match property {
        ObjectPropertyKind::ObjectProperty(property) if property.key.is_specific_static_name(name) => {
            Some(&property.value)
        }
        _ => None,
    })
}

/// The object a call is given at some place.
pub fn options<'b>(call: &'b CallExpression<'b>) -> impl Iterator<Item = &'b ObjectExpression<'b>> {
    call.arguments
        .iter()
        .filter_map(|argument| match argument.as_expression()?.get_inner_expression() {
            Expression::ObjectExpression(object) => Some(&**object),
            _ => None,
        })
}
