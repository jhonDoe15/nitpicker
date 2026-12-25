use super::super::catches::shapes::unwrap;
use super::logs::Logs;
use super::names::{callee_name, last_name, member_name};
use crate::typescript::rules::support::view::{Node, Value};
use regex::Regex;
use std::sync::LazyLock;

static PARSER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:parse\w*|URL|RegExp|decodeURI|decodeURIComponent|BigInt|atob)$").expect("parser")
});
static CHECK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"^(?:(?:is|has|can|supports|assert|validate|check|ensure)(?:[A-Z]\w*)?|String|Number|Boolean|trim|toString|slice|split",
        r"|replace|test|includes|startsWith|endsWith|toLowerCase|toUpperCase)$",
    ))
    .expect("check")
});
static READS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:read|fetch|load)|^stringify$").expect("reads"));

static NOT_RECOVERY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"^(?:cleanup|cleanUp|close|dispose|release|clear|stop|teardown|tearDown)(?:$|[A-Z_0-9])|^(?:empty|emptyList|emptyMap|emptySet|of|ofNullable|valueOf|singleton|singletonList|singletonMap|asList",
        r"|copyOf|none|absent|format|toString|equals|hashCode|name|ordinal|size|length|success|ok|just|completedFuture",
        r"|noContent|fail|map|filter|slice|join|split|trim|concat|from|stringify|keys|values|entries|freeze|assign",
        r"|String|Number|Boolean|Array|Object)$|^(?:is|has|to|empty|format)[A-Z]|[Dd]efault|^(?:assert|print|log",
        r"|warn|info|debug|trace|error|report|record|ignore|swallow|track|count|increment|metric|audit|alert|notify",
        r"|emit|dispatch)",
    ))
    .expect("names")
});
static GETTER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^get[A-Z]").expect("getter"));
static THROWS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:assertNever|unreachable|(?:re)?[tT]hrow(?:[A-Z]\w*)?)$").expect("throws"));
const ENDS: [&str; 3] = ["abort", "destroy", "terminate"];
static CONDITIONAL_THROW: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:re)?[tT]hrowIf(?:[A-Z]|$)").expect("conditional"));
static SETTER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^set[A-Z]").expect("setter"));
static TIMER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^set(?:Timeout|Immediate|Interval)$").expect("timer"));
static FAILURES: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)fail|reject|error|invalid|skip|problem").expect("list"));
static FAILURE_WORD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(?:failed|failure|error|errored|rejected)$").expect("word"));
static LISTENER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:on|handle)(?:[A-Z]\w*)?(?:Error|Failure|Failed)$").expect("listener"));
const PLAIN_RECEIVERS: [&str; 6] = ["JSON", "Object", "Array", "Math", "String", "Number"];

fn is_call(node: Node) -> bool {
    node.is("CallExpression") || node.is("NewExpression")
}

fn is_parse(call: Node) -> bool {
    callee_name(call).is_some_and(|name| PARSER.is_match(&name))
}

fn only_parses(statement: Node) -> bool {
    statement.subtree().all(|node| {
        if node.is("AwaitExpression") {
            return false;
        }
        if !is_call(node) {
            return true;
        }
        let name = node.node("callee").and_then(last_name).unwrap_or_default();
        let feeds_a_parse = node
            .ancestors()
            .take_while(|outer| *outer != statement)
            .any(|outer| is_call(outer) && is_parse(outer));
        !READS.is_match(&name) && (PARSER.is_match(&name) || CHECK.is_match(&name) || feeds_a_parse)
    })
}

pub fn only_parses_text(handler: Node) -> bool {
    let block = handler.parent().and_then(|statement| statement.node("block"));
    let statements = block.map(|block| block.nodes("body")).unwrap_or_default();
    let Some((first, rest)) = statements.split_first() else {
        return false;
    };
    let parses = first.subtree().any(|node| is_call(node) && is_parse(node));
    let answers = rest.len() <= 1
        && rest
            .iter()
            .all(|next| next.is("ReturnStatement") || next.is("IfStatement"));
    parses && answers && statements.iter().all(|statement| only_parses(*statement))
}

fn shows_giving_up<'s>(logs: &Logs<'_, '_, 's>, header: Node<'s>, target: Node<'s>, value: bool) -> bool {
    let flag = target.name();
    let waits_for = |node: Node| {
        let negated = node
            .parent()
            .is_some_and(|parent| parent.is("UnaryExpression") && parent.text("operator").as_deref() == Some("!"));
        node.is("Identifier") && node.name() == flag && negated == value
    };
    let condition = unwrap(header);
    let operand = match condition.text("operator").as_deref() {
        Some("!") if condition.is("UnaryExpression") => condition.node("argument").map(unwrap),
        _ => Some(condition),
    };
    if operand.is_some_and(waits_for) {
        return true;
    }
    let (Some(round), Some(symbol)) = (header.parent(), logs.scopes.variable_named(target)) else {
        return false;
    };
    header.subtree().any(waits_for)
        && logs
            .scopes
            .references(symbol)
            .iter()
            .any(|reference| reference.read && reference.identifier.start() > round.end())
}

pub fn retries_until_the_flag_flips<'s>(logs: &Logs<'_, '_, 's>, handler: Node<'s>) -> bool {
    let Some(attempt) = handler.parent() else { return false };
    let header = attempt
        .parent()
        .and_then(|block| block.parent())
        .and_then(|round| match round.kind() {
            "WhileStatement" | "DoWhileStatement" | "ForStatement" => round.node("test"),
            _ => None,
        });
    let last = attempt.node("block").and_then(|block| block.nodes("body").pop());
    let set = last
        .and_then(|statement| statement.node("expression"))
        .filter(|node| node.is("AssignmentExpression"));
    let (Some(header), Some(set)) = (header, set.filter(|set| set.text("operator").as_deref() == Some("="))) else {
        return false;
    };
    let target = set.node("left").filter(|left| left.is("Identifier"));
    let value = set.node("right").map(|right| right.get("value"));
    let (Some(target), Some(Value::Bool(value))) = (target, value) else {
        return false;
    };
    let leaves = handler
        .subtree()
        .any(|node| node.is("BreakStatement") || node.is("ReturnStatement"));
    !leaves && shows_giving_up(logs, header, target, value)
}

fn recovers_by_name<'s>(logs: &Logs<'_, '_, 's>, call: Node<'s>) -> bool {
    let Some(name) = callee_name(call) else { return false };
    let callee = call.node("callee").map(unwrap);
    if !callee.is_some_and(|callee| callee.is("Identifier") || member_name(callee).is_some()) {
        return false;
    }
    let receiver = callee
        .filter(|callee| callee.is("MemberExpression"))
        .and_then(|callee| callee.node("object"));
    let receiver = receiver.and_then(last_name);
    if receiver
        .as_deref()
        .is_some_and(|receiver| PLAIN_RECEIVERS.contains(&receiver))
    {
        return false;
    }
    if receiver.as_deref() == Some("Promise") {
        let argument = call.nodes("arguments").first().copied().map(unwrap);
        return argument.is_some_and(|argument| argument.is("CallExpression") && recovers_by_name(logs, argument));
    }
    let setter = SETTER.is_match(&name) && !TIMER.is_match(&name);
    !NOT_RECOVERY.is_match(&name) && !setter && !logs.is_log(call)
}

fn only_reads(function: Node) -> bool {
    let Some(body) = function.node("body") else {
        return false;
    };
    let answer = match body.kind() {
        "BlockStatement" => match body.nodes("body").as_slice() {
            [only] if only.is("ReturnStatement") => only.node("argument"),
            _ => return false,
        },
        _ => Some(body),
    };
    answer.is_none_or(|value| value.descendants().into_iter().all(|node| !is_call(node)))
}

fn asks_a_source<'s>(logs: &Logs<'_, '_, 's>, call: Node<'s>, waited: bool) -> bool {
    if !callee_name(call).is_some_and(|name| GETTER.is_match(&name)) {
        return true;
    }
    match logs.local_function(call) {
        Some(function) => !only_reads(function),
        None => waited || own_call(call) || !call.nodes("arguments").is_empty(),
    }
}

pub fn ends_or_throws(call: Node) -> bool {
    let Some(name) = callee_name(call) else { return false };
    let other = call
        .node("callee")
        .map(unwrap)
        .filter(|callee| callee.is("MemberExpression"));
    let another = other
        .and_then(|callee| callee.node("object"))
        .is_some_and(|object| !object.is("ThisExpression"));
    let ends = ENDS.contains(&name.as_str()) || closes_another(call, &name);
    let throws = THROWS.is_match(&name) && !CONDITIONAL_THROW.is_match(&name);
    throws || (another && ends)
}

fn closes_another(call: Node, name: &str) -> bool {
    let receiver = call
        .node("callee")
        .map(unwrap)
        .and_then(|callee| callee.node("object"))
        .and_then(last_name);
    let helper = receiver
        .is_some_and(|receiver| receiver == "fs" || receiver.starts_with(|letter: char| letter.is_ascii_uppercase()));
    name == "close" && !call.nodes("arguments").is_empty() && !helper
}

pub fn returns_a_second_source<'s>(logs: &Logs<'_, '_, 's>, statement: Node<'s>, handler: Node<'s>) -> bool {
    let Some(returned) = statement
        .node("argument")
        .map(unwrap)
        .filter(|value| value.is("Identifier"))
    else {
        return false;
    };
    let Some(symbol) = logs.scopes.variable_named(returned) else {
        return false;
    };
    logs.scopes.defs(symbol).into_iter().any(|definition| {
        let init = definition
            .node
            .node("init")
            .map(unwrap)
            .filter(|init| init.is("AwaitExpression"));
        let call = init.map(awaited).filter(|call| call.is("CallExpression"));
        handler.contains(definition.name)
            && call.is_some_and(|call| recovers_by_name(logs, call) && asks_a_source(logs, call, true))
    })
}

fn awaited(value: Node) -> Node {
    let mut value = unwrap(value);
    while value.is("AwaitExpression")
        || (value.is("UnaryExpression") && value.text("operator").as_deref() == Some("void"))
    {
        let Some(inner) = value.node("argument") else { break };
        value = unwrap(inner);
    }
    value
}

fn own_call(call: Node) -> bool {
    call.node("callee").map(unwrap).is_some_and(|callee| {
        callee.is("Identifier") || callee.node("object").is_some_and(|object| object.is("ThisExpression"))
    })
}

pub fn recovers<'s>(logs: &Logs<'_, '_, 's>, statement: Node<'s>) -> bool {
    let key = match statement.kind() {
        "ReturnStatement" => "argument",
        "ExpressionStatement" => "expression",
        _ => return false,
    };
    let Some(value) = statement.node(key).map(unwrap) else {
        return false;
    };
    let Some(call) = Some(awaited(value)).filter(|call| call.is("CallExpression")) else {
        return false;
    };
    let waited = value.is("AwaitExpression");
    let returned = statement.is("ReturnStatement");
    let discarded_getter = !returned && !waited && callee_name(call).is_some_and(|name| GETTER.is_match(&name));
    !discarded_getter
        && (returned || own_call(call))
        && recovers_by_name(logs, call)
        && asks_a_source(logs, call, waited)
}

fn says_failed(value: Node) -> bool {
    value.is("ObjectExpression")
        && value.nodes("properties").into_iter().any(|property| {
            let key = property.node("key").and_then(|key| key.name()).unwrap_or_default();
            let denied = property
                .node("value")
                .is_some_and(|value| value.get("value") == Value::Bool(false));
            (["ok", "success", "valid"].contains(&key.as_ref()) && denied) || key == "reason" || key == "error"
        })
}

pub fn keeps_failure(call: Node) -> bool {
    let Some(callee) = call.node("callee").filter(|callee| callee.is("MemberExpression")) else {
        return false;
    };
    let adds = member_name(callee).is_some_and(|name| ["push", "add", "set"].contains(&name.as_str()));
    let collection = callee
        .node("object")
        .and_then(last_name)
        .is_some_and(|name| FAILURES.is_match(&name));
    let marks = |argument: Node| argument.text("value").is_some_and(|text| FAILURE_WORD.is_match(&text));
    adds && (collection
        || call
            .nodes("arguments")
            .into_iter()
            .map(unwrap)
            .any(|value| says_failed(value) || marks(value)))
}

pub fn tells_listener(call: Node) -> bool {
    callee_name(call).is_some_and(|name| LISTENER.is_match(&name))
}

pub fn is_empty_value(value: Node) -> bool {
    let value = unwrap(value);
    match value.kind() {
        "ArrayExpression" => value.list("elements").is_empty(),
        "ObjectExpression" => value.nodes("properties").is_empty(),
        "NewExpression" => is_empty_collection(value),
        "Identifier" => value.name().as_deref() == Some("undefined"),
        "Literal" => match value.get("value") {
            Value::Null | Value::Bool(false) => !value.has("regex"),
            Value::Number(_) => value.text("raw").as_deref() == Some("0"),
            Value::Text(..) => value.text("value").is_some_and(|text| text.is_empty()),
            _ => false,
        },
        _ => false,
    }
}

pub fn is_empty_collection(created: Node) -> bool {
    let collection = created.node("callee").and_then(last_name);
    let kinds = ["Map", "Set", "WeakMap", "WeakSet", "Array"];
    collection.is_some_and(|name| kinds.contains(&name.as_str())) && created.nodes("arguments").is_empty()
}

pub fn is_empty_object(object: Node) -> bool {
    let properties = object.nodes("properties");
    let denies = |property: &Node| {
        let key = property.node("key").and_then(|key| key.name()).unwrap_or_default();
        ["ok", "success", "valid"].contains(&key.as_ref())
    };
    properties.iter().all(|property| {
        !denies(property) && property.is("Property") && property.node("value").is_some_and(is_empty_value)
    })
}
