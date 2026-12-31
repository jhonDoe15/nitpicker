pub mod facts;

use super::consumers::Consumer;
use super::judge::{Body, Site};
use crate::typescript::outlived_timeout::world::World;
use crate::typescript::outlived_timeout::world::at::At;
use crate::typescript::support::words::words;
use facts::Facts;
use oxc_ast::AstKind;

const ACCEPTED: &[&str] = &[
    "analytics",
    "metrics",
    "metric",
    "telemetry",
    "stats",
    "cache",
    "presence",
    "typing",
    "heartbeat",
    "prefetch",
];
const CLEARING: &[&str] = &[
    "invalidate",
    "invalidation",
    "evict",
    "clear",
    "purge",
    "delete",
    "del",
    "remove",
];

fn is_harmless(name: &str) -> bool {
    let words = words(name);
    let has = |list: &[&str]| words.iter().any(|word| list.contains(&word.as_str()));
    has(ACCEPTED) && !has(CLEARING)
}

pub fn is_accepted_name<'w>(world: &World<'w>, consumer: &Consumer<'w>, work: &[At<'w>]) -> bool {
    let class = consumer.handler.ancestors().find_map(|above| match above.kind() {
        AstKind::Class(class) => class.id.as_ref().map(|id| id.name.to_string()),
        _ => None,
    });
    let names = world.names_of(consumer.handler);
    let of_consumer = consumer.queue.iter().chain(class.iter()).chain(&names);
    let calls = !work.is_empty()
        && work
            .iter()
            .all(|call| call.callee().is_some_and(|callee| is_harmless(callee.text())));
    of_consumer.map(String::as_str).any(is_harmless) || calls
}

pub fn comes_again(consumer: &Consumer, facts: &Facts) -> bool {
    consumer.queue.as_deref().is_some_and(|queue| facts.repeats(queue))
}

pub fn accepted<'w>(world: &World<'w>, consumer: &Consumer<'w>, body: &Body<'w, '_>, site: &Site<'w>) -> bool {
    is_accepted_name(world, consumer, &body.work_in(site.protected))
}

fn listens<'w>(world: &World<'w>, function: At<'w>) -> bool {
    let result = function.parameters().get(1).and_then(|second| second.bound());
    result.is_some_and(|result| !super::judge::ends_after(world, result, 0))
}

pub fn is_read<'w>(world: &World<'w>, consumer: &Consumer<'w>, facts: &Facts) -> bool {
    let queue = consumer.queue.as_deref();
    if queue.is_some_and(|queue| facts.reads(queue)) {
        return true;
    }
    let whole = world.whole(consumer.handler.file);
    whole.all().any(|at| match at.kind() {
        AstKind::CallExpression(_) => {
            at.called() == "on"
                && at.argument(0).and_then(|event| world.string(event)).as_deref() == Some("completed")
                && at.argument(1).is_some_and(|listener| listens(world, listener))
        }
        AstKind::MethodDefinition(it) => {
            let listener = at.to(&*it.value);
            it.decorators
                .iter()
                .any(|decorator| at.to(&decorator.expression).text().contains("'completed'"))
                && listens(world, listener)
        }
        _ => false,
    })
}
