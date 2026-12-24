//! `fixed-values/locale-per-item.mts`: a locale method with options, which builds a formatter for every element.
use super::super::constants::constant_list;
use super::super::per_call::enclosing_function;
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::patterns::syntax::resolve_constant;
use crate::typescript::rules::react::is_function;
use crate::typescript::rules::runtime::processes::resolve::symbol_references;
use crate::typescript::rules::runtime::sync_apis::contexts::{bound_variable, is_startup_function};
use crate::typescript::rules::security_values::member_name;
use crate::typescript::rules::support::view::{Node, Value};

const DATE_METHODS: [&str; 2] = ["toLocaleDateString", "toLocaleTimeString"];
const DATE_OPTIONS: [&str; 16] = ["dateStyle", "timeStyle", "weekday", "era", "year", "month", "day", "dayPeriod", "hour", "minute", "second", "fractionalSecondDigits", "timeZone", "timeZoneName", "hour12", "hourCycle"];
const ITERATIONS: [&str; 12] = ["map", "flatMap", "forEach", "filter", "reduce", "reduceRight", "some", "every", "find", "findIndex", "findLast", "findLastIndex"];
const SORTS: [&str; 2] = ["sort", "toSorted"];
const LOOPS: [&str; 5] = ["ForStatement", "ForOfStatement", "ForInStatement", "WhileStatement", "DoWhileStatement"];
const SHORT_LIST: usize = 20;

struct Repeater<'v> {
    scope: Node<'v>,
    entry: Node<'v>,
}

fn key_name(entry: Node) -> Option<String> {
    let key = entry.node("key").filter(|key| entry.is("Property") && key.is("Identifier"))?;
    key.name().map(|name| name.into_owned())
}

fn options_of<'v>(env: Env<'_, '_, 'v>, call: Node<'v>, method: &str) -> Option<Node<'v>> {
    let at = if method == "localeCompare" { 2 } else { 1 };
    let options = call.list("arguments").into_iter().nth(at).flatten().filter(|options| !options.is("SpreadElement"))?;
    let value = resolve_constant(env.scopes, options);
    (value.is("ObjectExpression") && !value.list("properties").is_empty() && constant_list(env.scopes, &[Some(value)])).then_some(value)
}

fn formatter_of(method: &str, options: Node) -> &'static str {
    if method == "localeCompare" {
        return "Intl.Collator";
    }
    let date = options.nodes("properties").into_iter().any(|entry| key_name(entry).is_some_and(|name| DATE_OPTIONS.contains(&name.as_str())));
    if date || DATE_METHODS.contains(&method) { "Intl.DateTimeFormat" } else { "Intl.NumberFormat" }
}

fn is_short_list<'v>(env: Env<'_, '_, 'v>, list: Node<'v>) -> bool {
    let value = resolve_constant(env.scopes, list);
    let elements = value.list("elements");
    value.is("ArrayExpression") && elements.len() <= SHORT_LIST && elements.iter().all(|element| element.is_none_or(|element| !element.is("SpreadElement")))
}

fn is_short_length(node: Option<Node>) -> bool {
    node.filter(|node| node.is("ObjectExpression")).is_some_and(|node| {
        node.nodes("properties").into_iter().any(|entry| {
            key_name(entry).as_deref() == Some("length")
                && entry.node("value").is_some_and(|value| value.is("Literal") && matches!(value.get("value"), Value::Number(length) if length <= SHORT_LIST as f64))
        })
    })
}

fn iterated_by<'v>(env: Env<'_, '_, 'v>, function: Node<'v>) -> bool {
    let Some(call) = function.parent().filter(|call| call.is("CallExpression")) else { return false };
    let Some(callee) = call.node("callee").filter(|callee| callee.is("MemberExpression")) else { return false };
    let (Some(method), Some(object)) = (member_name(callee), callee.node("object")) else { return false };
    let arguments = call.list("arguments");
    let first = arguments.first().copied().flatten();
    if method == "from" && object.is("Identifier") && object.name().as_deref() == Some("Array") {
        return arguments.get(1).copied().flatten() == Some(function) && !is_short_length(first) && !first.is_some_and(|list| is_short_list(env, list));
    }
    first == Some(function) && (SORTS.contains(&method.as_str()) || ITERATIONS.contains(&method.as_str())) && !is_short_list(env, object)
}

fn sort_of<'v>(env: Env<'_, '_, 'v>, function: Node<'v>) -> Option<Node<'v>> {
    let variable = bound_variable(env, function)?;
    symbol_references(env, function, variable).into_iter().find_map(|reference| {
        let identifier = reference.identifier;
        identifier.parent().filter(|call| {
            call.is("CallExpression")
                && call.node("callee").is_some_and(|callee| callee.is("MemberExpression") && member_name(callee).is_some_and(|name| SORTS.contains(&name.as_str())))
                && call.list("arguments").first().copied().flatten() == Some(identifier)
        })
    })
}

fn loops_over<'v>(env: Env<'_, '_, 'v>, looped: Node<'v>, child: Node<'v>) -> bool {
    match looped.kind() {
        "ForOfStatement" => looped.node("body") == Some(child) && !looped.node("right").is_some_and(|list| is_short_list(env, list)),
        "ForInStatement" => looped.node("body") == Some(child),
        "ForStatement" => looped.node("init") != Some(child),
        _ => true,
    }
}

fn repeater_of<'v>(env: Env<'_, '_, 'v>, node: Node<'v>) -> Option<Repeater<'v>> {
    let mut child = node;
    let mut repeater = None;
    for current in node.ancestors() {
        if LOOPS.contains(&current.kind()) && loops_over(env, current, child) {
            repeater = Some(Repeater { scope: current, entry: current });
        }
        if is_function(current) {
            let entry = if iterated_by(env, current) { current.parent() } else { sort_of(env, current) };
            let Some(entry) = entry else { return repeater };
            repeater = Some(Repeater { scope: current, entry });
        }
        child = current;
    }
    repeater
}

fn depends_on_item<'v>(env: Env<'_, '_, 'v>, locale: Node<'v>, repeater: Node<'v>) -> bool {
    match locale.kind() {
        "Literal" => false,
        "ArrayExpression" => locale.list("elements").into_iter().any(|element| element.is_none_or(|element| depends_on_item(env, element, repeater))),
        "MemberExpression" if !locale.flag("computed") => locale.node("object").is_none_or(|object| depends_on_item(env, object, repeater)),
        "Identifier" => env
            .scopes
            .declared_named(locale)
            .and_then(|symbol| env.scopes.defs(symbol).into_iter().next())
            .is_some_and(|definition| definition.name.ancestors().any(|ancestor| ancestor == repeater)),
        _ => true,
    }
}

fn runs_again<'v>(env: Env<'_, '_, 'v>, entry: Node<'v>) -> bool {
    enclosing_function(entry).is_some_and(|owner| !is_startup_function(env, owner))
}

/// `localePerItem`: the method and the formatter it builds.
pub fn locale_per_item<'v>(env: Env<'_, '_, 'v>, call: Node<'v>) -> Option<(String, &'static str)> {
    let callee = call.node("callee").filter(|callee| callee.is("MemberExpression") && !callee.flag("computed"))?;
    let method = member_name(callee)?;
    if method != "toLocaleString" && method != "localeCompare" && !DATE_METHODS.contains(&method.as_str()) {
        return None;
    }
    let options = options_of(env, call, &method)?;
    let at = usize::from(method == "localeCompare");
    let locale = call.list("arguments").into_iter().nth(at).flatten().filter(|locale| !locale.is("SpreadElement"))?;
    let repeater = repeater_of(env, call)?;
    (!depends_on_item(env, locale, repeater.scope) && runs_again(env, repeater.entry)).then(|| {
        let formatter = formatter_of(&method, options);
        (method, formatter)
    })
}
