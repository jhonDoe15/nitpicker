use super::{Consumer, Library, Settle, method_subject, origin};
use crate::typescript::outlived_timeout::world::World;
use crate::typescript::outlived_timeout::world::at::At;
use oxc_ast::AstKind;
use oxc_ast::ast::{ClassElement, Decorator, MethodDefinition};

const BULL: &[&str] = &["@nestjs/bull"];
const BULLMQ: &[&str] = &["@nestjs/bullmq"];
const RABBIT: &[&str] = &["@golevelup/nestjs-rabbitmq"];
const EVENTS: &[&str] = &["@nestjs/microservices"];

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

struct Class<'w, 'c> {
    world: &'c World<'w>,
    at: At<'w>,
}

impl<'w> Class<'w, '_> {
    fn decorator(&self, list: &'w [Decorator<'w>], name: &str, packages: &[&str]) -> Option<At<'w>> {
        list.iter().find_map(|decorator| {
            let written = self.at.to(&decorator.expression).bare();
            let named = written.callee().unwrap_or(written);
            let (package, path) = origin::package(self.world, named)?;
            (path == name && packages.contains(&package.as_str())).then_some(written)
        })
    }

    fn has(&self, method: &'w MethodDefinition<'w>, name: &str, packages: &[&str]) -> bool {
        self.decorator(&method.decorators, name, packages).is_some()
    }

    fn kind(&self, method: &'w MethodDefinition<'w>, processor: Option<Library>) -> Option<(Library, Settle)> {
        let handler = self.at.to(&*method.value);
        let is_process = method.key.static_name().is_some_and(|name| name == "process");
        match processor {
            Some(Library::BullMq) if is_process => Some((Library::BullMq, Settle::Return)),
            Some(Library::Bull) if self.has(method, "Process", BULL) => {
                let takes_done = handler.parameters().len() > 1;
                Some((Library::Bull, if takes_done { Settle::Done } else { Settle::Return }))
            }
            _ if self.has(method, "RabbitSubscribe", RABBIT) => Some((Library::RabbitSubscribe, Settle::Return)),
            _ if self.has(method, "EventPattern", EVENTS) => event_broker(self.world, handler),
            _ => None,
        }
    }

    fn processor(&self, list: &'w [Decorator<'w>]) -> Option<(At<'w>, Library)> {
        self.decorator(list, "Processor", BULLMQ)
            .map(|found| (found, Library::BullMq))
            .or_else(|| {
                self.decorator(list, "Processor", BULL)
                    .map(|found| (found, Library::Bull))
            })
    }
}

pub fn of<'w>(world: &World<'w>, class: At<'w>) -> Vec<Consumer<'w>> {
    let AstKind::Class(it) = class.kind() else {
        return Vec::new();
    };
    let read = Class { world, at: class };
    let processor = read.processor(&it.decorators);
    let queue = processor.and_then(|(found, _)| queue_of(world, found));
    let consumer = |element: &'w ClassElement<'w>| {
        let ClassElement::MethodDefinition(method) = element else {
            return None;
        };
        let (library, settle) = read.kind(method, processor.map(|(_, library)| library))?;
        let handler = class.to(&*method.value);
        Some(Consumer {
            handler,
            library,
            settle,
            subject: method_subject(handler).unwrap_or_default(),
            queue: queue.clone(),
        })
    };
    it.body.body.iter().filter_map(consumer).collect()
}
