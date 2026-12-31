use crate::typescript::failures::signs::logs::{LOGGERS, SERVICES};
use crate::typescript::hidden_failure::consumers::origin;
use crate::typescript::outlived_timeout::world::World;
use crate::typescript::outlived_timeout::world::at::{At, Name};
use crate::typescript::support::words::words;
use oxc_ast::AstKind;

const LEVELS: &[&str] = &[
    "critical",
    "debug",
    "error",
    "exception",
    "fatal",
    "info",
    "log",
    "trace",
    "verbose",
    "warn",
    "warning",
];
const SETTLES: &[&str] = &["ack", "resolveOffset", "commitOffsets", "heartbeat"];
const NOTES: &[&str] = &["log", "updateProgress", "discard"];
const FORMATS: &[&str] = &[
    "String",
    "Number",
    "Boolean",
    "toString",
    "stringify",
    "join",
    "slice",
    "toISOString",
    "inspect",
    "format",
    "now",
    "replace",
    "replaceAll",
    "trim",
    "substring",
    "split",
];
const ELSEWHERE: &[&str] = &[
    "alert",
    "bugsnag",
    "capture",
    "datadog",
    "increment",
    "insert",
    "metric",
    "metrics",
    "notify",
    "report",
    "rollbar",
    "save",
    "send",
    "sentry",
    "track",
];
const STORES: &[&str] = &["create", "dispatch", "enqueue", "persist", "publish", "upsert"];
const QUEUES: &[&str] = &["dead", "dlq", "failed", "failures", "letter", "queue"];
const COLLECTS: &[&str] = &["add", "push"];
const MAX_DEPTH: usize = 3;

#[derive(Default)]
pub struct Caught<'w> {
    pub returns: bool,
    pub does_something: bool,
    pub collects: bool,
    pub depth: usize,
    pub written: Vec<Name<'w>>,
}

pub fn is_parameter(at: At) -> bool {
    at.name()
        .is_some_and(|name| matches!(name.declaration().kind(), AstKind::FormalParameter(_)))
}

pub fn is_logger(word: &str) -> bool {
    word == "logging" || LOGGERS.contains(&word) && !SERVICES.contains(&word)
}

fn is_log(call: At) -> bool {
    let Some(callee) = call.callee() else { return false };
    let last_word = |text: &str| words(text).pop().unwrap_or_default();
    let Some((object, method)) = callee.member() else {
        let name = callee.text();
        return is_logger(name) || words(name).first().is_some_and(|word| word == "log");
    };
    let owner = object.member().map_or_else(|| object.text(), |(_, name)| name);
    object.text() == "console"
        || LEVELS.contains(&method) && is_logger(&last_word(owner))
        || words(method).first().is_some_and(|word| word == "log")
        || object.text() == "process.stdout"
}

fn is_done(call: At) -> bool {
    let is_plain = call
        .argument(0)
        .is_none_or(|first| first.text() == "null" || first.text() == "undefined");
    call.called() == "done" && call.callee().is_some_and(is_parameter) && is_plain
}

pub fn is_quiet_call<'w>(world: &World<'w>, call: At<'w>, depth: usize) -> bool {
    let called = call.called();
    let member = call.callee().and_then(At::member);
    let is_settle = SETTLES.contains(&called) || is_done(call);
    let is_note = member.is_some_and(|(object, method)| NOTES.contains(&method) && is_parameter(object));
    if is_settle || is_note || FORMATS.contains(&called) {
        return true;
    }
    match call.callee().and_then(|callee| origin::function(world, callee)) {
        Some(function) if is_log(call) => !tells_elsewhere(world, function, depth),
        Some(function) => depth < MAX_DEPTH && only_tells(world, function, depth + 1),
        None => is_log(call),
    }
}

fn tells_elsewhere<'w>(world: &World<'w>, function: At<'w>, depth: usize) -> bool {
    function.all().filter(|inner| inner.callee().is_some()).any(|call| {
        let callee = call.callee().map_or("", At::text);
        let adds_to_a_queue =
            call.called() == "add" && words(callee).iter().any(|word| QUEUES.contains(&word.as_str()));
        let first = words(call.called()).into_iter().next();
        let stores = adds_to_a_queue || first.is_some_and(|word| STORES.contains(&word.as_str()));
        let is_report = stores || words(callee).iter().any(|word| ELSEWHERE.contains(&word.as_str()));
        let inner = || call.callee().and_then(|callee| origin::function(world, callee));
        is_report
            || depth < MAX_DEPTH
                && world.step(1)
                && inner().is_some_and(|inner| inner != function && tells_elsewhere(world, inner, depth + 1))
    })
}

fn only_tells<'w>(world: &World<'w>, function: At<'w>, depth: usize) -> bool {
    let Some(body) = function.body() else { return false };
    let mut caught = Caught {
        depth,
        ..Caught::default()
    };
    world.step(1) && is_quiet(world, body, &mut caught)
}

fn is_told_back(at: At) -> bool {
    at.all().any(|inner| match inner.kind() {
        AstKind::ObjectProperty(it) => {
            it.key.is_specific_static_name("itemIdentifier")
                || it.key.is_specific_static_name("batchItemFailures") && inner.to(&it.value).text() != "[]"
        }
        _ => false,
    })
}

fn collection(call: At<'_>) -> Option<Name<'_>> {
    let (object, method) = call.callee()?.member()?;
    let name = object.name().filter(|_| COLLECTS.contains(&method))?;
    let is_local = !matches!(name.declaration().kind(), AstKind::FormalParameter(_))
        && name.declaration().function() == call.function().and_then(outer);
    is_local.then_some(name)
}

fn outer(function: At) -> Option<At> {
    function
        .ancestors()
        .filter(|above| above.is_function())
        .last()
        .or(Some(function))
}

fn root(target: At) -> Option<Name> {
    match target.member() {
        Some((object, _)) => root(object),
        None => target.name(),
    }
}

fn children(at: At<'_>) -> impl Iterator<Item = At<'_>> {
    at.all().skip(1).filter(move |inner| inner.parent() == at)
}

fn is_quiet_in_call<'w>(world: &World<'w>, at: At<'w>, caught: &mut Caught<'w>) -> bool {
    caught.does_something = true;
    let collected = collection(at).filter(|_| caught.collects);
    let is_collected = collected.is_some() && !at.arguments().into_iter().any(is_told_back);
    caught.written.extend(collected);
    (is_collected || is_quiet_call(world, at, caught.depth))
        && at
            .arguments()
            .into_iter()
            .all(|argument| argument.is_function() || is_quiet(world, argument, caught))
}

fn is_quiet_write<'w>(world: &World<'w>, at: At<'w>, caught: &mut Caught<'w>) -> bool {
    let AstKind::AssignmentExpression(it) = at.kind() else {
        return false;
    };
    let target = at.to(&it.left);
    let Some(name) = root(target).filter(|_| !target.text().starts_with("this.")) else {
        return false;
    };
    caught.does_something = true;
    caught.written.push(name);
    is_quiet(world, at.to(&it.right), caught)
}

fn is_quiet_return<'w>(world: &World<'w>, at: At<'w>, caught: &mut Caught<'w>) -> bool {
    let AstKind::ReturnStatement(it) = at.kind() else {
        return false;
    };
    let Some(value) = it.argument.as_ref().map(|value| at.to(value)) else {
        return true;
    };
    if value.text() != "undefined" {
        caught.returns = true;
    }
    !is_told_back(value) && is_quiet(world, value, caught)
}

pub fn is_quiet<'w>(world: &World<'w>, at: At<'w>, caught: &mut Caught<'w>) -> bool {
    if !world.step(1) {
        return false;
    }
    match at.kind() {
        AstKind::ThrowStatement(_) | AstKind::YieldExpression(_) | AstKind::ImportExpression(_) => false,
        AstKind::NewExpression(it) => {
            let made = it.callee.get_identifier_reference().map(|name| name.name.as_str());
            matches!(made, Some("Date" | "Error"))
        }
        AstKind::CallExpression(_) => is_quiet_in_call(world, at, caught),
        AstKind::AssignmentExpression(_) => is_quiet_write(world, at, caught),
        AstKind::ReturnStatement(_) => is_quiet_return(world, at, caught),
        AstKind::Function(_) | AstKind::ArrowFunctionExpression(_) => true,
        _ => children(at).all(|child| is_quiet(world, child, caught)),
    }
}
