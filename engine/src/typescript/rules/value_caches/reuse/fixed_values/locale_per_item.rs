//! `fixed-values/locale-per-item.mts`: a locale method with options, which builds a formatter for every element.
use super::super::constants::constant_list;
use super::super::per_call::enclosing_function;
use super::super::repeats::loops::repeater_of;
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::patterns::syntax::resolve_constant;
use crate::typescript::rules::runtime::sync_apis::contexts::is_startup_function;
use crate::typescript::rules::security_values::{member_name, static_key};
use crate::typescript::rules::support::view::Node;

const DATE_METHODS: [&str; 2] = ["toLocaleDateString", "toLocaleTimeString"];
const DATE_OPTIONS: [&str; 16] = [
    "dateStyle",
    "timeStyle",
    "weekday",
    "era",
    "year",
    "month",
    "day",
    "dayPeriod",
    "hour",
    "minute",
    "second",
    "fractionalSecondDigits",
    "timeZone",
    "timeZoneName",
    "hour12",
    "hourCycle",
];
const NUMBER_OPTIONS: [&str; 29] = [
    "style",
    "currency",
    "currencyDisplay",
    "currencySign",
    "unit",
    "unitDisplay",
    "notation",
    "compactDisplay",
    "signDisplay",
    "useGrouping",
    "minimumIntegerDigits",
    "minimumFractionDigits",
    "maximumFractionDigits",
    "minimumSignificantDigits",
    "maximumSignificantDigits",
    "roundingMode",
    "roundingPriority",
    "roundingIncrement",
    "trailingZeroDisplay",
    "numberingSystem",
    "calendar",
    "localeMatcher",
    "formatMatcher",
    "sensitivity",
    "numeric",
    "ignorePunctuation",
    "usage",
    "caseFirst",
    "collation",
];

fn key_name(entry: Node) -> Option<String> {
    static_key(entry).filter(|_| entry.is("Property"))
}

fn has_known_key(options: Node) -> bool {
    options.nodes("properties").into_iter().any(|entry| {
        key_name(entry)
            .is_some_and(|name| DATE_OPTIONS.contains(&name.as_str()) || NUMBER_OPTIONS.contains(&name.as_str()))
    })
}

fn options_of<'v>(env: Env<'_, '_, 'v>, call: Node<'v>, method: &str) -> Option<Node<'v>> {
    let at = if method == "localeCompare" { 2 } else { 1 };
    let options = call
        .list("arguments")
        .into_iter()
        .nth(at)
        .flatten()
        .filter(|options| !options.is("SpreadElement"))?;
    let value = resolve_constant(env.scopes, options);
    (value.is("ObjectExpression") && has_known_key(value) && constant_list(env.scopes, &[Some(value)])).then_some(value)
}

fn formatter_of(method: &str, options: Node) -> &'static str {
    if method == "localeCompare" {
        return "Intl.Collator";
    }
    let date = options
        .nodes("properties")
        .into_iter()
        .any(|entry| key_name(entry).is_some_and(|name| DATE_OPTIONS.contains(&name.as_str())));
    if date || DATE_METHODS.contains(&method) {
        "Intl.DateTimeFormat"
    } else {
        "Intl.NumberFormat"
    }
}

fn depends_on_item<'v>(env: Env<'_, '_, 'v>, locale: Node<'v>, repeater: Node<'v>) -> bool {
    match locale.kind() {
        "Literal" => false,
        "ArrayExpression" => locale
            .list("elements")
            .into_iter()
            .any(|element| element.is_none_or(|element| depends_on_item(env, element, repeater))),
        "MemberExpression" if !locale.flag("computed") => locale
            .node("object")
            .is_none_or(|object| depends_on_item(env, object, repeater)),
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
    let callee = call
        .node("callee")
        .filter(|callee| callee.is("MemberExpression") && !callee.flag("computed"))?;
    let method = member_name(callee)?;
    if method != "toLocaleString" && method != "localeCompare" && !DATE_METHODS.contains(&method.as_str()) {
        return None;
    }
    let options = options_of(env, call, &method)?;
    let at = usize::from(method == "localeCompare");
    let locale = call
        .list("arguments")
        .into_iter()
        .nth(at)
        .flatten()
        .filter(|locale| !locale.is("SpreadElement"))?;
    let repeater = repeater_of(env, call)?;
    (!depends_on_item(env, locale, repeater.scope) && runs_again(env, repeater.entry)).then(|| {
        let formatter = formatter_of(&method, options);
        (method, formatter)
    })
}
