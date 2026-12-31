use super::{Consumer, Library, Settle, method_subject, origin};
use crate::typescript::outlived_timeout::world::World;
use crate::typescript::outlived_timeout::world::at::At;
use oxc_ast::AstKind;
use oxc_ast::ast::{ClassElement, Decorator};

const BULL: &[&str] = &["@nestjs/bull"];
const BULLMQ: &[&str] = &["@nestjs/bullmq"];
const RABBIT: &[&str] = &["@golevelup/nestjs-rabbitmq"];
const EVENTS: &[&str] = &["@nestjs/microservices"];

fn decorator<'w>(
    world: &World<'w>,
    at: At<'w>,
    list: &'w [Decorator<'w>],
    name: &str,
    packages: &[&str],
) -> Option<At<'w>> {
    list.iter().find_map(|decorator| {
        let written = at.to(&decorator.expression).bare();
        let named = written.callee().unwrap_or(written);
        let (package, path) = origin::package(world, named)?;
        (path == name && packages.contains(&package.as_str())).then_some(written)
    })
}

fn queue_of<'w>(world: &World<'w>, processor: At<'w>) -> Option<String> {
    let given = processor.argument(0)?;
    world.string(given).or_else(|| {
        let object = world.object(given)?;
        world.string(world.property(object, "name")?)
    })
}

fn event_broker<'w>(world: &World<'w>, function: At<'w>) -> Option<(Library, Settle)> {
    function
        .parameters()
        .into_iter()
        .find_map(|parameter| match origin::written_type(world, parameter)?.0.as_str() {
            "RmqContext" => Some((Library::Amqp, Settle::Call("ack"))),
            "KafkaContext" => Some((Library::Kafka, Settle::Call("commitOffsets"))),
            _ => None,
        })
}

pub fn of<'w>(world: &World<'w>, class: At<'w>) -> Vec<Consumer<'w>> {
    let AstKind::Class(it) = class.kind() else {
        return Vec::new();
    };
    let processor = decorator(world, class, &it.decorators, "Processor", BULLMQ)
        .map(|found| (found, Library::BullMq))
        .or_else(|| decorator(world, class, &it.decorators, "Processor", BULL).map(|found| (found, Library::Bull)));
    let queue = processor.and_then(|(found, _)| queue_of(world, found));
    let mut consumers = Vec::new();
    for element in &it.body.body {
        let ClassElement::MethodDefinition(method) = element else {
            continue;
        };
        let handler = class.to(&*method.value);
        let has = |name: &str, packages: &[&str]| decorator(world, class, &method.decorators, name, packages).is_some();
        let is_process = method.key.static_name().is_some_and(|name| name == "process");
        let kind = match processor {
            Some((_, Library::BullMq)) if is_process => Some((Library::BullMq, Settle::Return)),
            Some((_, Library::Bull)) if has("Process", BULL) => {
                let takes_done = handler.parameters().len() > 1;
                Some((Library::Bull, if takes_done { Settle::Done } else { Settle::Return }))
            }
            _ if has("RabbitSubscribe", RABBIT) => Some((Library::RabbitSubscribe, Settle::Return)),
            _ if has("EventPattern", EVENTS) => event_broker(world, handler),
            _ => None,
        };
        if let Some((library, settle)) = kind {
            consumers.push(Consumer {
                handler,
                library,
                settle,
                subject: method_subject(handler).unwrap_or_default(),
                queue: queue.clone(),
            });
        }
    }
    consumers
}
