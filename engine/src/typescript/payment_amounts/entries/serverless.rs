use crate::typescript::value_flow::{Function, Module, key_name};
use oxc_ast::ast::{BindingPattern, Expression, FormalParameter, TSType, TSTypeAnnotation, TSTypeName};

const EVENT_TYPES: [&str; 9] = [
    "APIGatewayProxyEvent",
    "APIGatewayProxyEventV2",
    "APIGatewayEvent",
    "APIGatewayProxyEventV2WithJWTAuthorizer",
    "APIGatewayProxyEventV2WithLambdaAuthorizer",
    "APIGatewayProxyWithCognitoAuthorizerEvent",
    "APIGatewayProxyWithLambdaAuthorizerEvent",
    "HandlerEvent",
    "LambdaFunctionURLEvent",
];
const EVENT_KEYS: [&str; 8] = [
    "body",
    "queryStringParameters",
    "multiValueQueryStringParameters",
    "pathParameters",
    "httpMethod",
    "rawQuery",
    "rawQueryString",
    "rawUrl",
];
const HANDLER_TYPES: [&str; 5] = [
    "APIGatewayProxyHandler",
    "APIGatewayProxyHandlerV2",
    "APIGatewayProxyWithCognitoAuthorizerHandler",
    "APIGatewayProxyWithLambdaAuthorizerHandler",
    "LambdaFunctionURLHandler",
];
const NETLIFY_PACKAGE: &str = "@netlify/functions";

fn type_ref_name<'a>(name: &'a TSTypeName<'a>) -> Option<&'a str> {
    match name {
        TSTypeName::IdentifierReference(id) => Some(id.name.as_str()),
        TSTypeName::QualifiedName(qualified) => Some(qualified.right.name.as_str()),
        _ => None,
    }
}

pub fn annotation_name<'a>(annotation: Option<&'a TSTypeAnnotation<'a>>) -> Option<&'a str> {
    let TSType::TSTypeReference(found) = &annotation?.type_annotation else {
        return None;
    };
    type_ref_name(&found.type_name)
}

pub fn type_name<'a>(parameter: &'a FormalParameter<'a>) -> Option<&'a str> {
    annotation_name(parameter.type_annotation.as_deref())
}

fn is_netlify_handler_ref(source: &Module, name: &TSTypeName) -> bool {
    match name {
        TSTypeName::IdentifierReference(id) => source
            .imports
            .get(id.name.as_str())
            .is_some_and(|import| import.source == NETLIFY_PACKAGE && import.name.as_deref() == Some("Handler")),
        TSTypeName::QualifiedName(qualified) => {
            let TSTypeName::IdentifierReference(namespace) = &qualified.left else {
                return false;
            };
            qualified.right.name == "Handler"
                && source
                    .imports
                    .get(namespace.name.as_str())
                    .is_some_and(|import| import.source == NETLIFY_PACKAGE && import.name.is_none())
        }
        _ => false,
    }
}

pub fn is_serverless_handler_type(source: &Module, ts_type: &TSType) -> bool {
    let TSType::TSTypeReference(found) = ts_type else {
        return false;
    };
    type_ref_name(&found.type_name).is_some_and(|name| HANDLER_TYPES.contains(&name))
        || is_netlify_handler_ref(source, &found.type_name)
}

pub fn cast_type<'a>(mut expression: &'a Expression<'a>) -> Option<&'a TSType<'a>> {
    loop {
        match expression {
            Expression::ParenthesizedExpression(inner) => expression = &inner.expression,
            Expression::TSAsExpression(cast) => return Some(&cast.type_annotation),
            Expression::TSSatisfiesExpression(cast) => return Some(&cast.type_annotation),
            _ => return None,
        }
    }
}

pub fn takes_an_event(function: Function) -> bool {
    let Some(first) = function.parameters().items.first() else {
        return false;
    };
    if let Some(annotation) = first.type_annotation.as_deref()
        && !matches!(
            annotation.type_annotation,
            TSType::TSAnyKeyword(_) | TSType::TSUnknownKeyword(_)
        )
    {
        return annotation_name(Some(annotation)).is_some_and(|name| EVENT_TYPES.contains(&name));
    }
    let pattern = match &first.pattern {
        BindingPattern::AssignmentPattern(assigned) => &assigned.left,
        other => other,
    };
    match pattern {
        BindingPattern::BindingIdentifier(id) => id.name == "event",
        BindingPattern::ObjectPattern(object) => object
            .properties
            .iter()
            .filter_map(|property| key_name(&property.key))
            .any(|key| EVENT_KEYS.contains(&key.as_str())),
        _ => false,
    }
}
