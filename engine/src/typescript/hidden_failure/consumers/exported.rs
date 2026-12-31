use super::{Consumer, Library, Settle, origin};
use crate::typescript::outlived_timeout::world::World;
use crate::typescript::outlived_timeout::world::at::At;
use crate::typescript::outlived_timeout::world::names::Value;
use oxc_ast::AstKind;

fn is_named<'w>(world: &World<'w>, at: At<'w>, names: &[&str]) -> bool {
    origin::written_type(world, at).is_some_and(|(name, value)| {
        names.contains(&name.as_str()) && matches!(value, Value::Package { ref package, .. } if package == "aws-lambda")
    })
}

fn is_lambda<'w>(world: &World<'w>, function: At<'w>) -> bool {
    let parameter = function.parameters().first().copied();
    parameter.is_some_and(|parameter| is_named(world, parameter, &["SQSEvent"]))
        || is_named(world, function.up(), &["SQSHandler"])
}

fn is_cloudflare<'w>(world: &World<'w>, function: At<'w>) -> bool {
    let above = function.up();
    let is_queue = match above.kind() {
        AstKind::ObjectProperty(it) => it.key.is_specific_static_name("queue"),
        _ => false,
    };
    let typed = function
        .parameters()
        .first()
        .copied()
        .and_then(|parameter| origin::written_type(world, parameter));
    is_queue && typed.is_some_and(|(name, _)| name == "MessageBatch")
}

pub fn of<'w>(world: &World<'w>, function: At<'w>) -> Option<Consumer<'w>> {
    let library = if is_lambda(world, function) {
        Library::Lambda
    } else if is_cloudflare(world, function) {
        Library::Cloudflare
    } else {
        return None;
    };
    let subject = if library == Library::Cloudflare {
        "queue".to_string()
    } else {
        world.names_of(function).into_iter().next().unwrap_or_default()
    };
    Some(Consumer {
        handler: function,
        library,
        settle: Settle::Return,
        subject,
        queue: None,
    })
}
