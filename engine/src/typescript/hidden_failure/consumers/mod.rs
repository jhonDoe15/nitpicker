mod brokers;
mod decorated;
mod exported;
pub mod origin;
mod queues;

use crate::typescript::outlived_timeout::world::World;
use crate::typescript::outlived_timeout::world::at::{At, File};
use oxc_ast::AstKind;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Library {
    BullMq,
    Bull,
    PgBoss,
    PgBossBatch,
    BeeQueue,
    Agenda,
    Kafka,
    Amqp,
    RabbitSubscribe,
    Lambda,
    SqsConsumer,
    PubSub,
    Cloudflare,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Settle {
    Return,
    Call(&'static str),
    Done,
    GivenBack,
}

#[derive(Clone)]
pub struct Consumer<'w> {
    pub handler: At<'w>,
    pub library: Library,
    pub settle: Settle,
    pub subject: String,
    pub queue: Option<String>,
}

pub fn found<'w>(world: &World<'w>, file: &'w File<'w>) -> Vec<Consumer<'w>> {
    let mut consumers = Vec::new();
    for at in world.whole(file).all() {
        match at.kind() {
            AstKind::NewExpression(_) | AstKind::CallExpression(_) => {
                consumers.extend(queues::of(world, at));
                consumers.extend(brokers::of(world, at));
            }
            AstKind::Class(_) => consumers.extend(decorated::of(world, at)),
            AstKind::Function(_) | AstKind::ArrowFunctionExpression(_) => {
                consumers.extend(exported::of(world, at));
            }
            _ => {}
        }
    }
    consumers
}

pub fn method_subject(function: At) -> Option<String> {
    let method = function.parent();
    let AstKind::MethodDefinition(it) = method.kind() else {
        return None;
    };
    let name = it.key.static_name()?;
    let class = method.ancestors().find_map(|above| match above.kind() {
        AstKind::Class(class) => class.id.as_ref().map(|id| id.name.to_string()),
        _ => None,
    })?;
    Some(format!("{class}.{}", name.display()))
}

pub struct Taken {
    pub library: Library,
    pub settle: Settle,
    pub queue: Option<String>,
}

pub fn handled<'w>(world: &World<'w>, given: At<'w>, taken: Taken) -> Option<Consumer<'w>> {
    let Taken { library, settle, queue } = taken;
    let handler = origin::function(world, given)?;
    let subject = method_subject(handler)
        .or_else(|| queue.clone())
        .or_else(|| world.names_of(handler).into_iter().next())
        .or_else(|| handler.ancestors().find_map(method_subject))
        .unwrap_or_default();
    Some(Consumer {
        handler,
        library,
        settle,
        subject,
        queue,
    })
}
