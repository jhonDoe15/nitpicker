use super::{Consumer, Library, Settle, handled, origin};
use crate::typescript::outlived_timeout::world::World;
use crate::typescript::outlived_timeout::world::at::At;
use oxc_ast::AstKind;

fn last_handler<'w>(world: &World<'w>, call: At<'w>) -> Option<At<'w>> {
    call.arguments()
        .into_iter()
        .rev()
        .find(|argument| origin::function(world, *argument).is_some())
}

fn option<'w>(world: &World<'w>, call: At<'w>, index: usize, name: &str) -> Option<At<'w>> {
    let object = world.object(call.argument(index)?)?;
    world.property(object, name)
}

fn processed<'w>(world: &World<'w>, call: At<'w>, object: At<'w>) -> Option<Consumer<'w>> {
    let (package, _) = origin::package(world, object)?;
    let library = match package.as_str() {
        "bull" => Library::Bull,
        "bee-queue" => Library::BeeQueue,
        _ => return None,
    };
    let given = last_handler(world, call)?;
    let takes_done = library == Library::Bull
        && origin::function(world, given).is_some_and(|handler| handler.parameters().len() > 1);
    let settle = if takes_done { Settle::Done } else { Settle::Return };
    handled(world, given, library, settle, origin::queue_name(world, object))
}

fn worked<'w>(world: &World<'w>, call: At<'w>, object: At<'w>) -> Option<Consumer<'w>> {
    if !origin::is_from(world, object, &["pg-boss"]) {
        return None;
    }
    let size = option(world, call, 1, "batchSize").and_then(|size| world.number(size));
    let is_batch = size.is_some_and(|size| size > 1.0);
    if option(world, call, 1, "perJobResults").is_some_and(|set| set.text() == "true") {
        return None;
    }
    let library = if is_batch {
        Library::PgBossBatch
    } else {
        Library::PgBoss
    };
    let queue = call.argument(0).and_then(|name| world.string(name));
    handled(world, last_handler(world, call)?, library, Settle::Return, queue)
}

pub fn of<'w>(world: &World<'w>, at: At<'w>) -> Option<Consumer<'w>> {
    if matches!(at.kind(), AstKind::NewExpression(_)) {
        let (package, path) = origin::package(world, at.callee()?)?;
        if package != "bullmq" || path != "Worker" {
            return None;
        }
        let queue = at.argument(0).and_then(|name| world.string(name));
        return handled(world, at.argument(1)?, Library::BullMq, Settle::Return, queue);
    }
    let (object, method) = at.callee()?.member()?;
    match method {
        "process" => processed(world, at, object),
        "work" => worked(world, at, object),
        "define" if origin::is_from(world, object, &["agenda", "@hokify/agenda"]) => {
            let queue = at.argument(0).and_then(|name| world.string(name));
            handled(world, last_handler(world, at)?, Library::Agenda, Settle::Return, queue)
        }
        _ => None,
    }
}
