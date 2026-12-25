//! What the calls of packages do that send, charge, queue and count, and which calls ask a model.
use super::{Act, Kind, Power};
use crate::typescript::outlived_timeout::known::things::Lib;
use crate::typescript::outlived_timeout::world::World;
use crate::typescript::outlived_timeout::world::at::At;
use crate::typescript::outlived_timeout::world::names::Value;
use oxc_ast::AstKind;

const COUNTING: [&str; 9] = [
    "incr",
    "incrby",
    "incrBy",
    "decr",
    "decrby",
    "decrBy",
    "incrbyfloat",
    "hincrby",
    "hIncrBy",
];
const LISTING: [&str; 6] = ["lpush", "rpush", "lPush", "rPush", "xadd", "xAdd"];

/// Whether the call hands a model tools and lets it take several steps.
fn has_steps<'w>(world: &World<'w>, options: At<'w>) -> bool {
    let Some(options) = world.object(options) else {
        return false;
    };
    if world.property(options, "tools").is_none() {
        return false;
    }
    let several = |limit: At<'w>| world.number(limit).is_none_or(|steps| steps > 1.0);
    let stops = world
        .property(options, "stopWhen")
        .is_some_and(|stop| match world.value(stop) {
            Value::Code(stop) if matches!(stop.kind(), AstKind::CallExpression(_)) => {
                matches!(stop.called(), "isStepCount" | "stepCountIs") && stop.argument(0).is_some_and(several)
            }
            _ => false,
        });
    stops
        || world
            .property(options, "maxSteps")
            .and_then(|limit| world.number(limit))
            .is_some_and(|steps| steps > 1.0)
}

pub fn method<'w>(world: &World<'w>, lib: Lib, names: &[&str], call: At<'w>) -> Option<Act> {
    let last = names.last().copied()?;
    let options = |index: usize| call.argument(index);
    match (lib, names) {
        (Lib::Resend, ["emails" | "batch", "send" | "create"]) => {
            Act::of(world.keyed(call, options(1), &["idempotencyKey"]), Kind::Mail)
        }
        (Lib::Nodemailer, ["sendMail"]) => Act::of(Power::Once, Kind::Mail),
        (Lib::Postmark, ["sendEmail" | "sendEmailWithTemplate" | "sendEmailBatch"]) => Act::of(Power::Once, Kind::Mail),
        (Lib::Twilio, ["messages" | "calls", "create"]) => Act::of(Power::Once, Kind::Text),
        (Lib::Slack, ["chat", "postMessage"]) => Act::of(Power::Once, Kind::Chat),
        (Lib::Stripe, [.., "create" | "createReversal" | "createBalanceTransaction"])
            if !names.contains(&"sessions") =>
        {
            Act::of(world.keyed(call, options(1), &["idempotencyKey"]), Kind::Money)
        }
        (Lib::Queue, ["add"]) => Act::of(world.keyed(call, options(2).or(options(1)), &["jobId"]), Kind::Job),
        (Lib::Queue, ["addBulk"]) => Act::of(Power::Once, Kind::Job),
        (Lib::Redis | Lib::RedisClient, [name]) if COUNTING.contains(name) || LISTING.contains(name) => {
            Act::of(Power::Counter, Kind::Counter)
        }
        (Lib::OpenAi, ["chat", "completions", "create" | "parse"] | ["responses", "create" | "parse"])
        | (Lib::Anthropic, ["messages", "create" | "parse"])
        | (Lib::Gemini, ["models", "generateContent"]) => Act::of(Power::Model, Kind::Model),
        (Lib::ToolLoop, _) if last == "generate" => {
            let agent = made_with(world, call);
            let is_loop = agent.is_some_and(|options| world.property(options, "tools").is_some());
            Act::of(if is_loop { Power::ModelSteps } else { Power::Model }, Kind::Model)
        }
        _ => None,
    }
}

/// The options that the object of a method call was made with.
fn made_with<'w>(world: &World<'w>, call: At<'w>) -> Option<At<'w>> {
    let (object, _) = call.callee()?.member()?;
    world.object(world.thing(object)?.made.argument(0)?)
}

pub fn package<'w>(world: &World<'w>, package: &str, path: &str, call: At<'w>) -> Option<Act> {
    let name = path.strip_prefix("default.").unwrap_or(path);
    match (package, name) {
        ("@sendgrid/mail", "send" | "sendMultiple") => Act::of(Power::Once, Kind::Mail),
        ("ai", "generateText" | "generateObject") => {
            let is_loop = call.argument(0).is_some_and(|options| has_steps(world, options));
            Act::of(if is_loop { Power::ModelSteps } else { Power::Model }, Kind::Model)
        }
        ("@openai/agents" | "@openai/agents-core", "run") => {
            let agent = world.thing(call.argument(0)?).filter(|agent| agent.lib == Lib::Agent)?;
            let options = world.object(agent.made.argument(0)?)?;
            world.property(options, "tools")?;
            Act::of(Power::ModelSteps, Kind::Model)
        }
        _ => None,
    }
}
