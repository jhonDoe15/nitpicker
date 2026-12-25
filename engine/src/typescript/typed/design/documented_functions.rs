//! Functions with documented parameters: where the two compilers give a parameter another type.
use super::annotations::is_made_from_tags;
use super::syntax::{T, expression, is_closure, unwrap};
use super::{At, Cx, Found};
use crate::typescript::types::nodes::ROOT;
use crate::typescript::types::server::{Signature, Symbol, Type};
use crate::typescript::types::tables::kind as K;
use serde_json::json;

fn is_pattern(t: T, parameter: u32) -> bool {
    t.child(parameter, "name")
        .is_some_and(|name| matches!(t.kind(name), K::OBJECT_BINDING_PATTERN | K::ARRAY_BINDING_PATTERN))
}

/// The function a comment stands above, or the one that is the value of what it stands above.
fn documented_function(t: T, comment: u32) -> Option<u32> {
    let host = t.parent(comment)?;
    let value = match t.kind(host) {
        kind if is_closure(kind) => Some(host),
        K::VARIABLE_STATEMENT => {
            let list = t.child(host, "declarationList")?;
            t.child(*t.listed(list, "declarations").first()?, "initializer")
        }
        K::EXPRESSION_STATEMENT => {
            let value = expression(t, host)?;
            t.child(value, "right").or(Some(value))
        }
        _ => t.child(host, "initializer").or_else(|| expression(t, host)),
    };
    value
        .map(|value| unwrap(t, value))
        .filter(|value| is_closure(t.kind(*value)))
}

/// Whether each `@param` tag gives its type to the same parameter. The JavaScript compiler finds the tag of a
/// plain parameter by its name and that of a destructured one by its position, TypeScript 7 in another way.
pub fn gives_parameters_alike(t: T, comment: u32) -> bool {
    let tags: Vec<u32> = t
        .children(comment)
        .filter(|tag| t.kind(*tag) == K::JS_DOC_PARAMETER_TAG)
        .collect();
    let Some(function) = documented_function(t, comment).filter(|_| !tags.is_empty()) else {
        return true;
    };
    let parameters = t.listed(function, "parameters");
    if !parameters.iter().any(|parameter| is_pattern(t, *parameter)) {
        return true;
    }
    let is_inside = |outer: u32, node: u32| t.pos(outer) <= t.pos(node) && t.end(node) <= t.end(outer);
    let is_named = |tag: u32, parameter: u32| {
        let (Some(tag), Some(name)) = (t.child(tag, "name"), t.child(parameter, "name")) else {
            return false;
        };
        t.node_text(tag) == t.node_text(name)
    };
    parameters.iter().enumerate().all(|(position, parameter)| {
        let by_name = || tags.iter().copied().find(|tag| is_named(*tag, *parameter));
        let tag = if is_pattern(t, *parameter) {
            tags.get(position).copied()
        } else {
            by_name()
        };
        let given = t
            .documented_child(*parameter, "type")
            .filter(|kind| is_inside(comment, *kind));
        match (tag.filter(|tag| t.child(*tag, "typeExpression").is_some()), given) {
            (Some(tag), Some(kind)) => is_inside(tag, kind),
            (tag, kind) => tag.is_none() && kind.is_none(),
        }
    })
}

/// The parameters of a function type written in a comment, `None` for a type that is only named.
fn written_parameters(t: T, kind: u32) -> Option<Vec<u32>> {
    match t.kind(kind) {
        K::FUNCTION_TYPE => Some(t.listed(kind, "parameters")),
        K::PARENTHESIZED_TYPE => t.children(kind).next().and_then(|inner| written_parameters(t, inner)),
        K::TYPE_LITERAL => {
            let members = t.listed(kind, "members");
            let signature = members
                .into_iter()
                .find(|member| t.kind(*member) == K::CALL_SIGNATURE)?;
            Some(t.listed(signature, "parameters"))
        }
        _ => None,
    }
}

/// How many parameters the function type has that a comment names, `None` when it takes any number.
fn named_parameters(cx: &mut Cx, at: At) -> Found<Option<usize>> {
    let Some(kind) = cx.type_at(at)? else { return Ok(None) };
    let kind: Option<Type> = cx.session.ask("getNonNullableType", json!({ "objectId": kind.id }))?;
    let Some(kind) = kind else { return Ok(None) };
    let signatures: Option<Vec<Signature>> = cx
        .session
        .ask("getSignaturesOfType", json!({ "type": kind.id, "kind": 0 }))?;
    let [signature] = &signatures.unwrap_or_default()[..] else {
        return Ok(None);
    };
    if let Some(declaration) = &signature.declaration {
        let declared = cx.at(declaration)?;
        let table = cx.table(declared.file);
        if table
            .listed(declared.node, "parameters")
            .iter()
            .any(|each| table.child(*each, "dotDotDotToken").is_some())
        {
            return Ok(None);
        }
    }
    let parameters: Option<Vec<Symbol>> = cx
        .session
        .ask("getParametersOfSignature", json!({ "objectId": signature.id }))?;
    Ok(parameters.map(|parameters| parameters.len()))
}

/// `/** @type {(cart: Cart) => void} */ const add = (cart, count) => ...`: TypeScript 7 does not use the type of
/// a function with more parameters than the type has. It does use a union above a returned function, which the
/// JavaScript compiler does not.
fn exceeds_type(cx: &mut Cx, t: T, file: u32, tag: u32) -> Found<bool> {
    let kind = t
        .child(tag, "typeExpression")
        .and_then(|expression| t.children(expression).next());
    let function = t.parent(tag).and_then(|comment| documented_function(t, comment));
    let (Some(kind), Some(function)) = (kind, function) else {
        return Ok(false);
    };
    let parameters = t.listed(function, "parameters");
    let host = t.parent(tag).and_then(|comment| t.parent(comment));
    if t.kind(kind) == K::UNION_TYPE && host.is_some_and(|host| t.kind(host) == K::RETURN_STATEMENT) {
        return Ok(true);
    }
    if let Some(written) = written_parameters(t, kind) {
        let has_rest = written
            .last()
            .is_some_and(|last| t.child(*last, "dotDotDotToken").is_some());
        return Ok(parameters.len() > written.len() && !has_rest);
    }
    let named = named_parameters(cx, At { file, node: kind })?;
    Ok(named.is_some_and(|named| parameters.len() > named))
}

pub fn differ(cx: &mut Cx, t: T, file: u32) -> Found<bool> {
    for tag in (ROOT..t.count()).filter(|node| t.kind(*node) == K::JS_DOC_TYPE_TAG) {
        if exceeds_type(cx, t, file, tag)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// `@param {...string} names` for the parameter `...names`. For any other parameter the JavaScript compiler
/// makes the type an array.
pub fn documents_rest(t: T, variadic: u32) -> bool {
    let tag = t
        .parent(variadic)
        .filter(|outer| t.kind(*outer) == K::JS_DOC_TYPE_EXPRESSION)
        .and_then(|expression| t.parent(expression));
    let Some(name) = tag
        .filter(|tag| t.kind(*tag) == K::JS_DOC_PARAMETER_TAG)
        .and_then(|tag| t.child(tag, "name"))
    else {
        return false;
    };
    let function = tag
        .and_then(|tag| t.parent(tag))
        .and_then(|comment| documented_function(t, comment));
    let parameters = function
        .map(|function| t.listed(function, "parameters"))
        .unwrap_or_default();
    parameters.into_iter().any(|parameter| {
        t.child(parameter, "dotDotDotToken").is_some()
            && t.child(parameter, "name")
                .is_some_and(|rest| t.node_text(rest) == t.node_text(name))
    })
}

/// `({ notify = () => false } = {}) => ...`: the JavaScript compiler takes the inner default for a function that
/// returns any boolean, TypeScript 7 for one that returns `false`.
pub fn has_literal_callback(t: T, parameter: u32) -> bool {
    if !is_pattern(t, parameter)
        || t.child(parameter, "initializer").is_none()
        || t.documented_child(parameter, "type").is_some()
    {
        return false;
    }
    (parameter..t.count())
        .take_while(|node| t.pos(*node) < t.end(parameter))
        .any(|node| match t.kind(node) {
            K::ARROW_FUNCTION => t.child(node, "body").is_some_and(|body| is_literal(t, body)),
            K::RETURN_STATEMENT => expression(t, node).is_some_and(|value| is_literal(t, value)),
            _ => false,
        })
}

fn is_literal(t: T, node: u32) -> bool {
    let value = unwrap(t, node);
    match t.kind(value) {
        K::PREFIX_UNARY_EXPRESSION => t.child(value, "operand").is_some_and(|operand| is_literal(t, operand)),
        kind => matches!(
            kind,
            K::TRUE_KEYWORD
                | K::FALSE_KEYWORD
                | K::STRING_LITERAL
                | K::NUMERIC_LITERAL
                | K::BIG_INT_LITERAL
                | K::NO_SUBSTITUTION_TEMPLATE_LITERAL
                | K::TEMPLATE_EXPRESSION
        ),
    }
}

/// `@param {() => void} [options.close]`, an optional function in the options of a parameter that has a
/// default value: the JavaScript compiler puts the function type in parentheses, which shows in the facts.
pub fn has_optional_function(t: T, parameter: u32) -> bool {
    let made = t.documented_child(parameter, "type").filter(|kind| {
        is_made_from_tags(t, *kind) && (t.child(parameter, "initializer").is_some() || is_argument(t, parameter))
    });
    let Some(made) = made else { return false };
    let inside = |node: &u32| std::iter::successors(Some(*node), |above| t.parent(*above)).any(|above| above == made);
    (made..t.count())
        .take_while(inside)
        .filter(|node| t.kind(*node) == K::PROPERTY_SIGNATURE && t.documented_child(*node, "postfixToken").is_some())
        .any(|property| {
            t.documented_child(property, "type")
                .is_some_and(|kind| is_function_type(t, kind))
        })
}

fn is_function_type(t: T, kind: u32) -> bool {
    match t.kind(kind) {
        K::FUNCTION_TYPE | K::CONSTRUCTOR_TYPE => true,
        K::PARENTHESIZED_TYPE => t.children(kind).any(|inner| is_function_type(t, inner)),
        K::TYPE_LITERAL => t
            .listed(kind, "members")
            .into_iter()
            .any(|member| t.kind(member) == K::CALL_SIGNATURE),
        _ => false,
    }
}

fn is_argument(t: T, parameter: u32) -> bool {
    t.parent(parameter)
        .and_then(|function| t.parent(function))
        .is_some_and(|parent| t.kind(parent) == K::CALL_EXPRESSION)
}
