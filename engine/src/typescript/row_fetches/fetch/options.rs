//! The options of a query, written in the call, spread into it or built by a project function, and whether they may
//! keep a row from asking.
use super::super::find::{Body, Callable, Module, resolve};
use super::super::value::{Bound, Env, Value, bound, eval, key_name};
use super::super::walk::bind_parameters;
use oxc_ast::ast::{Argument, CallExpression, Expression, ObjectExpression, ObjectPropertyKind, Statement};
use std::collections::HashMap;

const MAX_BUILDERS: usize = 3;
/// Options whose presence means a row may start with its answer and send nothing.
const FILLED: [&str; 3] = ["initialData", "placeholderData", "fallbackData"];

pub fn property<'b, 'a>(object: &'b ObjectExpression<'a>, name: &str) -> Option<&'b Expression<'a>> {
    object.properties.iter().find_map(|each| match each {
        ObjectPropertyKind::ObjectProperty(found) if key_name(&found.key) == Some(name) => Some(&found.value),
        _ => None,
    })
}

/// An `enabled` lets every row ask only when it checks nothing but the value asked for.
fn waits(enabled: &Value, path: &str) -> bool {
    let asked_for = |read: &String| read == path || read.starts_with(&format!("{path}."));
    let read: Vec<&String> = enabled.tests.iter().chain(&enabled.item).collect();
    enabled.other || read.is_empty() || !read.into_iter().all(asked_for)
}

fn object_holds(module: Module, env: &Env, options: &ObjectExpression, path: &str, depth: usize) -> bool {
    let enabled = property(options, "enabled").is_some_and(|enabled| {
        !matches!(enabled, Expression::BooleanLiteral(literal) if literal.value) && waits(&eval(env, enabled), path)
    });
    let skipped = property(options, "queryFn").is_some_and(|query| {
        let choice = query.get_inner_expression();
        matches!(choice, Expression::ConditionalExpression(choice) if eval(env, &choice.test).other)
    });
    enabled
        || skipped
        || FILLED.iter().any(|name| property(options, name).is_some())
        || options.properties.iter().any(|each| match each {
            ObjectPropertyKind::SpreadProperty(spread) => holds(module, env, &spread.argument, path, depth),
            ObjectPropertyKind::ObjectProperty(_) => false,
        })
}

fn record_holds(record: &Bound, path: &str) -> bool {
    match record {
        Bound::Record(fields, rest) => {
            rest.other
                || fields.get("enabled").is_some_and(|enabled| waits(enabled, path))
                || FILLED.iter().any(|name| fields.contains_key(*name))
        }
        Bound::One(value) => value.other,
    }
}

fn built_holds(module: Module, env: &Env, call: &CallExpression, path: &str, depth: usize) -> bool {
    let Expression::Identifier(callee) = call.callee.get_inner_expression() else {
        return false;
    };
    if matches!(callee.name.as_str(), "queryOptions" | "infiniteQueryOptions") {
        let first = call.arguments.first().and_then(Argument::as_expression);
        return first.is_some_and(|first| holds(module, env, first, path, depth));
    }
    let given: Vec<Bound> = call
        .arguments
        .iter()
        .map(|each| {
            each.as_expression()
                .map_or_else(|| Bound::One(Value::other()), |each| bound(env, each))
        })
        .collect();
    let mut held = false;
    resolve(module, &callee.name, &mut |found, callable| {
        held = held || returned_holds(found, callable, &given, path, depth + 1);
    });
    held
}

fn returned_holds(module: Module, callable: Callable, given: &[Bound], path: &str, depth: usize) -> bool {
    let mut env = HashMap::new();
    bind_parameters(&mut env, callable, given);
    match callable.body {
        Body::Expression(expression) => holds(module, &env, expression, path, depth),
        Body::Block(block) => block.statements.iter().any(|statement| match statement {
            Statement::ReturnStatement(found) => found
                .argument
                .as_ref()
                .is_some_and(|found| holds(module, &env, found, path, depth)),
            _ => false,
        }),
    }
}

/// Whether the options an expression stands for may keep a row from asking with the value at `path`.
pub fn holds(module: Module, env: &Env, options: &Expression, path: &str, depth: usize) -> bool {
    if depth > MAX_BUILDERS {
        return false;
    }
    match options.get_inner_expression() {
        Expression::ObjectExpression(object) => object_holds(module, env, object, path, depth),
        Expression::CallExpression(call) => built_holds(module, env, call, path, depth),
        Expression::Identifier(name) => env
            .get(name.name.as_str())
            .is_some_and(|known| record_holds(known, path)),
        _ => false,
    }
}
