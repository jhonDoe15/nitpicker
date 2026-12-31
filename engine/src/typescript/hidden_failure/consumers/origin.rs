use crate::typescript::outlived_timeout::world::World;
use crate::typescript::outlived_timeout::world::at::At;
use crate::typescript::outlived_timeout::world::names::Value;
use oxc_ast::AstKind;
use oxc_ast::ast::{TSType, TSTypeAnnotation, TSTypeName};

const MAX_HOPS: usize = 8;

pub fn annotation<'w>(at: At<'w>) -> Option<&'w TSTypeAnnotation<'w>> {
    match at.kind() {
        AstKind::FormalParameter(it) => it.type_annotation.as_deref(),
        AstKind::VariableDeclarator(it) => it.type_annotation.as_deref(),
        AstKind::PropertyDefinition(it) => it.type_annotation.as_deref(),
        _ => None,
    }
}

pub fn written_type<'w>(world: &World<'w>, at: At<'w>) -> Option<(String, Value<'w>)> {
    let TSType::TSTypeReference(reference) = &annotation(at)?.type_annotation else {
        return None;
    };
    let (first, last) = match &reference.type_name {
        TSTypeName::IdentifierReference(name) => (name, name.name.to_string()),
        TSTypeName::QualifiedName(qualified) => match &qualified.left {
            TSTypeName::IdentifierReference(name) => (name, qualified.right.name.to_string()),
            _ => return None,
        },
        TSTypeName::ThisExpression(_) => return None,
    };
    let value = at
        .to(&**first)
        .name()
        .and_then(|name| world.of_name(name))
        .unwrap_or(Value::Unknown);
    Some((last, value))
}

fn declared<'w>(world: &World<'w>, at: At<'w>) -> Option<At<'w>> {
    match at.kind() {
        AstKind::IdentifierReference(_) => at.name().map(crate::typescript::outlived_timeout::world::at::Name::declaration),
        AstKind::PropertyDefinition(_) => Some(at),
        _ => {
            let (object, name) = at.member()?;
            if !matches!(object.kind(), AstKind::ThisExpression(_)) {
                return None;
            }
            let class = object
                .ancestors()
                .find(|above| matches!(above.kind(), AstKind::Class(_)))?;
            let AstKind::Class(it) = class.kind() else { return None };
            world.step(1);
            it.body.body.iter().find_map(|element| match element {
                oxc_ast::ast::ClassElement::PropertyDefinition(field)
                    if field.key.static_name().is_some_and(|key| key == name) =>
                {
                    Some(class.to(&**field))
                }
                _ => None,
            })
        }
    }
}

pub fn package<'w>(world: &World<'w>, at: At<'w>) -> Option<(String, String)> {
    let mut at = at;
    for _ in 0..MAX_HOPS {
        let value = world.value(at);
        let next = match value {
            Value::Package { package, path } => return Some((package, path)),
            Value::Code(code) => match code.kind() {
                AstKind::CallExpression(_) => {
                    let callee = code.callee()?;
                    Some(callee.member().map_or(callee, |(object, _)| object))
                }
                AstKind::NewExpression(_) => code.callee(),
                _ => None,
            },
            _ => None,
        };
        let Some(next) = next else { break };
        at = next;
    }
    let place = match world.value(at) {
        Value::Parameter { parameter, .. } => parameter,
        _ => declared(world, at.awaited())?,
    };
    match written_type(world, place)? {
        (_, Value::Package { package, path }) => Some((package, path)),
        _ => None,
    }
}

pub fn is_from<'w>(world: &World<'w>, at: At<'w>, packages: &[&str]) -> bool {
    package(world, at).is_some_and(|(found, _)| packages.contains(&found.as_str()))
}

pub fn created<'w>(world: &World<'w>, at: At<'w>, wanted: impl Fn(At<'w>) -> bool) -> Option<At<'w>> {
    let mut at = at;
    for _ in 0..MAX_HOPS {
        let Value::Code(code) = world.value(at) else {
            return None;
        };
        if wanted(code) {
            return Some(code);
        }
        let callee = code.callee()?;
        at = callee.member().map_or(callee, |(object, _)| object);
    }
    None
}

pub fn queue_name<'w>(world: &World<'w>, at: At<'w>) -> Option<String> {
    if let Value::Parameter { parameter, path } = world.value(at) {
        let AstKind::FormalParameter(it) = parameter.kind() else {
            return None;
        };
        return it
            .decorators
            .iter()
            .filter(|_| path.is_empty())
            .find_map(|decorator| {
                let call = parameter.to(&decorator.expression);
                (call.called() == "InjectQueue")
                    .then(|| call.argument(0))
                    .flatten()
                    .and_then(|name| world.string(name))
            });
    }
    let made = created(world, at, |code| matches!(code.kind(), AstKind::NewExpression(_)))?;
    made.argument(0).and_then(|name| world.string(name))
}

pub fn function<'w>(world: &World<'w>, at: At<'w>) -> Option<At<'w>> {
    let at = at.awaited();
    if at.is_function() {
        return Some(at);
    }
    if matches!(at.kind(), AstKind::CallExpression(_)) {
        return (at.called() == "bind")
            .then(|| at.callee()?.member())
            .flatten()
            .and_then(|(object, _)| function(world, object));
    }
    match world.value(at) {
        Value::Code(code) if code.is_function() => Some(code),
        Value::Parameter { parameter, path } => {
            let (_, mut held) = written_type(world, parameter)?;
            for name in path {
                held = world.step_into(held, &name)?;
            }
            match held {
                Value::Code(code) if code.is_function() => Some(code),
                _ => None,
            }
        }
        _ => None,
    }
}
