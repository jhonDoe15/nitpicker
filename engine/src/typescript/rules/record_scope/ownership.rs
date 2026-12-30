//! The function around a query, whether it checks the caller's access or compares an owner field, and whether it sits
//! in admin or internal code.
use super::requests::decorators_of;
use super::sites::is_owner_field;
use crate::typescript::rules::effects::flow::is_function_like;
use crate::typescript::rules::effects::views::At;
use crate::typescript::rules::program_index::nodes::{callee_name, descendants_of, member_name, text_of};
use crate::typescript::rules::queries::js_patterns::{Folded, js_pattern};
use crate::typescript::types::tables::kind as k;
use regex::Regex;
use std::sync::LazyLock;

const COMPARISONS: [u32; 4] = [
    k::EQUALS_EQUALS_EQUALS_TOKEN,
    k::EXCLAMATION_EQUALS_EQUALS_TOKEN,
    k::EQUALS_EQUALS_TOKEN,
    k::EXCLAMATION_EQUALS_TOKEN,
];
const NAMED: [u32; 3] = [k::CLASS_DECLARATION, k::METHOD_DECLARATION, k::FUNCTION_DECLARATION];
const DECORATED: [u32; 7] = [
    k::PARAMETER,
    k::PROPERTY_DECLARATION,
    k::METHOD_DECLARATION,
    k::GET_ACCESSOR,
    k::SET_ACCESSOR,
    k::CLASS_EXPRESSION,
    k::CLASS_DECLARATION,
];

static CHECK_CALL: LazyLock<Regex> = LazyLock::new(|| {
    js_pattern(
        "access|permission|ownership|owns|belongsto|isowner|canuser|authoriz|assertcan|checkcan|ensurecan|isallowed|hasrole",
        true,
    )
});
static EXEMPT_NAME: LazyLock<Regex> =
    LazyLock::new(|| js_pattern("admin|internal|system|cron|worker|migration|webhook-handler", true));

fn matches(pattern: &Regex, text: &str) -> bool {
    pattern.is_match(&Folded::of(text).text)
}

/// `enclosingFunction`: the nearest function-like ancestor.
pub fn enclosing_function(node: &At) -> Option<At> {
    node.chain().skip(1).find(|ancestor| is_function_like(ancestor.kind()))
}

fn compares_owner(node: &At) -> bool {
    let operator = node.child("operatorToken").map(|token| token.kind());
    if !operator.is_some_and(|operator| COMPARISONS.contains(&operator)) {
        return false;
    }
    [node.child("left"), node.child("right")]
        .iter()
        .flatten()
        .any(|side| member_name(side).is_some_and(|name| is_owner_field(&name)))
}

/// `hasOwnershipCheck`: an access-check call that ends before the query, or an owner comparison anywhere.
pub fn has_ownership_check(function: &At, site: &At) -> bool {
    let site_start = site.table.start(site.index);
    let kinds = [k::CALL_EXPRESSION, k::BINARY_EXPRESSION];
    descendants_of(function, &kinds).iter().any(|node| {
        let check = node.is(k::CALL_EXPRESSION)
            && node.table.end(node.index) <= site_start
            && matches(&CHECK_CALL, &callee_name(node).unwrap_or_default());
        check || (node.is(k::BINARY_EXPRESSION) && compares_owner(node))
    })
}

fn is_exempt_node(node: &At) -> bool {
    let named = NAMED.contains(&node.kind())
        && node
            .child("name")
            .is_some_and(|name| matches(&EXEMPT_NAME, text_of(&name)));
    let decorators = if DECORATED.contains(&node.kind()) {
        decorators_of(node)
    } else {
        Vec::new()
    };
    named
        || decorators
            .iter()
            .any(|decorator| matches(&EXEMPT_NAME, text_of(decorator)))
}

/// `isExemptContext`: the file's path, or a class, method or function around the query, names admin or internal
/// work, by name or decorator.
pub fn is_exempt_context(site: &At) -> bool {
    matches(&EXEMPT_NAME, &site.path) || site.chain().any(|node| is_exempt_node(&node))
}
