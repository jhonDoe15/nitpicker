//! Functions of the project that hand on what they read from JSON, with no type or with the one their caller names.
use crate::typescript::lossy_json::project::{File, Top, declared};
use crate::typescript::lossy_json::reads::raw::{Raw, callee, made_in};
use crate::typescript::lossy_json::types::{Lost, lost, lost_bound};
use oxc_ast::AstKind;
use oxc_ast::ast::{
    Argument, CallExpression, ClassElement, Expression, ObjectExpression, ObjectPropertyKind, TSType, TSTypeName,
};
use oxc_span::{GetSpan, Span};
use std::cell::Cell;
use std::collections::HashMap;

const MAX_DEPTH: u32 = 5;

thread_local! {
    static INSIDE: Cell<u32> = const { Cell::new(0) };
}

pub struct Wrapper {
    pub raw: Raw,
    /// How many leading members of each lost path belong to what the wrapper puts around the caller's type.
    pub around: usize,
    /// What its type says is lost, when the caller names the types.
    pub lost: Vec<Lost>,
}

fn mentions(text: &str, name: &str) -> bool {
    let part = |letter: char| letter.is_alphanumeric() || letter == '_';
    text.match_indices(name)
        .any(|(at, _)| !text[..at].ends_with(part) && !text[at + name.len()..].starts_with(part))
}

fn names_a_type(written: &TSType) -> bool {
    match written {
        TSType::TSAnyKeyword(_) | TSType::TSUnknownKeyword(_) => false,
        TSType::TSTypeReference(reference) => !matches!(&reference.type_name,
            TSTypeName::IdentifierReference(name) if name.name == "const"),
        _ => true,
    }
}

/// The function at `span` of `file`, seen from a caller whose type arguments say `given`.
fn read_function(file: &File, span: Span, given: &[Vec<Lost>]) -> Option<Wrapper> {
    let (_, kind) = file
        .nodes
        .within(span)
        .find(|(_, kind)| matches!(kind, AstKind::Function(_) | AstKind::ArrowFunctionExpression(_)))?;
    let (parameters, written) = match kind {
        AstKind::Function(function) => (&function.type_parameters, &function.return_type),
        AstKind::ArrowFunctionExpression(arrow) => (&arrow.type_parameters, &arrow.return_type),
        _ => return None,
    };
    let mut generics: Vec<&str> = parameters
        .iter()
        .flat_map(|declared| &declared.params)
        .map(|each| each.name.name.as_str())
        .collect();
    let over = |text: &str| generics.iter().any(|name| mentions(text, name));
    let values = file.returns(span);
    let raw = values.iter().find_map(|value| {
        let typed = match value.without_parentheses() {
            Expression::TSAsExpression(cast) => Some(&cast.type_annotation),
            _ => None,
        };
        let settled = typed.is_some_and(|typed| names_a_type(typed) && !over(file.nodes.text(typed.span())));
        file.raw(value, 1).filter(|_| !settled)
    })?;
    let written = written.as_ref().map(|annotation| &annotation.type_annotation);
    if written.is_some_and(|written| {
        let text = file.nodes.text(written.span());
        names_a_type(written) && !over(text) && !matches!(text, "Promise<any>" | "Promise<unknown>")
    }) {
        return None;
    }
    let bound: HashMap<String, Vec<Lost>> = generics
        .drain(..)
        .map(str::to_string)
        .zip(given.iter().cloned().chain(std::iter::repeat(Vec::new())))
        .collect();
    let lost = match written {
        Some(written) => lost_bound(file.module, written, bound),
        None => given.first().filter(|_| !bound.is_empty()).cloned().unwrap_or_default(),
    };
    let around = lost
        .iter()
        .filter_map(|lost| {
            let inner = given.iter().flatten().filter(|inner| inner.kind == lost.kind);
            let ends = inner.filter(|inner| lost.path.ends_with(&inner.path));
            ends.map(|inner| lost.path.len() - inner.path.len()).min()
        })
        .min()
        .unwrap_or(0);
    Some(Wrapper { raw, lost, around })
}

fn read_found(file: &File, found: Top, given: &[Vec<Lost>]) -> Option<Wrapper> {
    let span = match found {
        Top::Function(function) => function.span,
        other => match other.value()?.get_inner_expression() {
            value @ (Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_)) => value.span(),
            _ => return None,
        },
    };
    read_function(file, span, given)
}

/// The method `name` of the class that `span` holds.
fn method(file: &File, span: Span, name: &str, given: &[Vec<Lost>]) -> Option<Wrapper> {
    let found = file.nodes.within(span).find_map(|(_, kind)| match kind {
        AstKind::Class(class) => class.body.body.iter().find_map(|element| match element {
            ClassElement::MethodDefinition(method) if method.key.name().is_some_and(|key| key == name) => {
                Some(method.value.span)
            }
            _ => None,
        }),
        _ => None,
    })?;
    read_function(file, found, given)
}

/// The method `name` of an object literal.
fn property(file: &File, object: &ObjectExpression, name: &str, given: &[Vec<Lost>]) -> Option<Wrapper> {
    let value = object.properties.iter().find_map(|each| match each {
        ObjectPropertyKind::ObjectProperty(property) if property.key.is_specific_static_name(name) => {
            Some(property.value.span())
        }
        _ => None,
    })?;
    read_function(file, value, given)
}

fn resolve(file: &File, call: &CallExpression, given: &[Vec<Lost>]) -> Option<Wrapper> {
    match callee(call)? {
        (name, None) => declared(file, name, &mut |file, found| read_found(file, found, given)).flatten(),
        (name, Some(Expression::ThisExpression(this))) => {
            let around = file
                .nodes
                .within(file.module.program.span)
                .find_map(|(_, kind)| match kind {
                    AstKind::Class(class) if class.span.contains_inclusive(this.span) => Some(class.span),
                    _ => None,
                })?;
            method(file, around, name, given)
        }
        (name, Some(Expression::Identifier(owner))) => {
            let made = declared(file, &owner.name, &mut |file, found| {
                let value = found.value().map(Expression::get_inner_expression);
                if let Some(Expression::ObjectExpression(object)) = value {
                    return property(file, object, name, given);
                }
                let Some(Expression::NewExpression(made)) = value else {
                    return None;
                };
                let Expression::Identifier(class) = &made.callee else {
                    return None;
                };
                declared(file, &class.name, &mut |file, found| match found {
                    Top::Class(class) => method(file, class.span, name, given),
                    _ => None,
                })
                .flatten()
            });
            made.flatten()
        }
        _ => None,
    }
}

/// The project function that `call` calls, when its result is read from JSON.
pub fn wrapper_of(file: &File, call: &CallExpression) -> Option<Wrapper> {
    let inside = INSIDE.get();
    if inside >= MAX_DEPTH {
        return None;
    }
    let given: Vec<Vec<Lost>> = call
        .type_arguments
        .iter()
        .flat_map(|arguments| &arguments.params)
        .map(|written| lost(file.module, written))
        .collect();
    INSIDE.set(inside + 1);
    let found = resolve(file, call, &given);
    INSIDE.set(inside);
    let handed = call.arguments.iter().filter_map(Argument::as_expression);
    let revivers = handed.filter(|each| each.get_inner_expression().is_function());
    let made: Vec<&str> = revivers
        .flat_map(|each| made_in(file.nodes.text(each.span())))
        .collect();
    found.map(|mut wrapper| {
        wrapper.raw.revived.extend(made);
        wrapper
    })
}
