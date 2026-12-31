use super::{Consumer, Library, Settle, Taken, handled, origin};
use crate::typescript::outlived_timeout::world::World;
use crate::typescript::outlived_timeout::world::at::At;
use oxc_ast::AstKind;

fn flag<'w>(world: &World<'w>, object: At<'w>, name: &str) -> Option<bool> {
    match world.property(object, name)?.text() {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

fn kafka<'w>(world: &World<'w>, call: At<'w>, consumer: At<'w>) -> Vec<Consumer<'w>> {
    let Some(options) = call.argument(0).and_then(|options| world.object(options)) else {
        return Vec::new();
    };
    if !origin::is_from(world, consumer, &["kafkajs"]) {
        return Vec::new();
    }
    let group = origin::created(world, consumer, |code| code.called() == "consumer")
        .and_then(|made| world.object(made.argument(0)?))
        .and_then(|made| world.property(made, "groupId"))
        .and_then(|group| world.string(group));
    let commits = flag(world, options, "autoCommit") == Some(false);
    let resolves = flag(world, options, "eachBatchAutoResolve") == Some(false);
    ["eachMessage", "eachBatch"]
        .iter()
        .filter_map(|name| {
            let settle = match *name {
                "eachBatch" if resolves => Settle::Call("resolveOffset"),
                _ if commits => Settle::Call("commitOffsets"),
                _ => Settle::Return,
            };
            let given = world.property(options, name)?;
            handled(
                world,
                given,
                Taken {
                    library: Library::Kafka,
                    settle,
                    queue: group.clone(),
                },
            )
        })
        .collect()
}

fn amqp<'w>(world: &World<'w>, call: At<'w>, channel: At<'w>) -> Option<Consumer<'w>> {
    if !origin::is_from(world, channel, &["amqplib", "amqplib/callback_api"]) {
        return None;
    }
    let options = call.argument(2).and_then(|options| world.object(options));
    if options.is_some_and(|options| flag(world, options, "noAck") == Some(true)) {
        return None;
    }
    let queue = call.argument(0).and_then(|name| world.string(name));
    handled(
        world,
        call.argument(1)?,
        Taken {
            library: Library::Amqp,
            settle: Settle::Call("ack"),
            queue,
        },
    )
}

fn sqs<'w>(world: &World<'w>, call: At<'w>) -> Vec<Consumer<'w>> {
    let Some(options) = call.argument(0).and_then(|options| world.object(options)) else {
        return Vec::new();
    };
    if flag(world, options, "shouldDeleteMessages") == Some(false) {
        return Vec::new();
    }
    let settle = if flag(world, options, "alwaysAcknowledge") == Some(true) {
        Settle::Return
    } else {
        Settle::GivenBack
    };
    ["handleMessage", "handleMessageBatch"]
        .iter()
        .filter_map(|name| {
            let given = world.property(options, name)?;
            let mut found = handled(
                world,
                given,
                Taken {
                    library: Library::SqsConsumer,
                    settle,
                    queue: None,
                },
            )?;
            found.subject = (*name).to_string();
            Some(found)
        })
        .collect()
}

fn pubsub<'w>(world: &World<'w>, call: At<'w>, subscription: At<'w>) -> Option<Consumer<'w>> {
    let is_message = call.argument(0).and_then(|event| world.string(event)).as_deref() == Some("message");
    if !is_message || !origin::is_from(world, subscription, &["@google-cloud/pubsub"]) {
        return None;
    }
    let queue = origin::created(world, subscription, |code| code.called() == "subscription")
        .and_then(|made| world.string(made.argument(0)?));
    handled(
        world,
        call.argument(1)?,
        Taken {
            library: Library::PubSub,
            settle: Settle::Call("ack"),
            queue,
        },
    )
}

pub fn of<'w>(world: &World<'w>, at: At<'w>) -> Vec<Consumer<'w>> {
    let Some((object, method)) = at.callee().and_then(At::member) else {
        return match at.callee() {
            Some(callee)
                if matches!(at.kind(), AstKind::NewExpression(_))
                    && origin::is_from(world, callee, &["sqs-consumer"]) =>
            {
                sqs(world, at)
            }
            _ => Vec::new(),
        };
    };
    match method {
        "run" => kafka(world, at, object),
        "consume" => amqp(world, at, object).into_iter().collect(),
        "create" if origin::is_from(world, object, &["sqs-consumer"]) => sqs(world, at),
        "on" => pubsub(world, at, object).into_iter().collect(),
        _ => Vec::new(),
    }
}
