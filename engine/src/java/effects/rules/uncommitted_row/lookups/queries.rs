//! Which argument of a query method is the id of the row it asks for: by the conditions of its `@Query`, or by its
//! name.
use crate::java::bytecode::class::Method;
use crate::java::bytecode::descriptor;
use crate::java::effects::classes::annotations::{self, Annotated};
use crate::java::effects::stale::bulk::{MODIFYING, NATIVE_QUERY, QUERY, comparison, position, split};
use regex::Regex;
use std::sync::LazyLock;

const READS: &[&str] = &[
    "find", "get", "read", "query", "search", "load", "fetch", "lookup", "exists",
];
/// What follows the property in a query method that does not ask for the row of that id.
const OTHERS: &[&str] = &["Not", "LessThan", "GreaterThan", "Before", "After", "In"];

/// The entity a query reads, its alias, and its conditions.
static SELECT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?is)^\s*(?:select\b.*?\s)?from\s+(\S+)(?:\s+as)?(?:\s+(\w+))?\b.*?\swhere\s+(.*?)[\s;]*$")
        .expect("pattern")
});
static REST: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?is)\s(?:order|group)\s+by\s.*$").expect("pattern"));

/// The argument that is the id of the row, for a method of a repository; `method` is its declaration when it is known.
pub fn id_argument(name: &str, method: Option<&Method>, ids: &[String]) -> Option<usize> {
    let query = method.and_then(|method| Some((method, method.any_annotation(&[QUERY, NATIVE_QUERY])?)));
    let Some((method, query)) = query else {
        return by_name(name, ids);
    };
    if method.annotation(MODIFYING).is_some() {
        return None;
    }
    by_text(annotations::strings(Some(query), "value").first()?, method, ids)
}

fn by_text(text: &str, method: &Method, ids: &[String]) -> Option<usize> {
    let found = SELECT.captures(text)?;
    let alias = found.get(2).map(|alias| alias.as_str());
    let conditions = REST.replace(&found[3], "");
    if split(&conditions, "or").len() > 1 {
        return None;
    }
    let single = || (descriptor::argument_count(&method.desc) == 1).then_some(0);
    split(&conditions, "and").iter().find_map(|condition| {
        let (written, property, parameter) = comparison(condition)?;
        let row = written.is_none() || written == alias || written == Some(&found[1]);
        let id = property == "id" || ids.iter().any(|id| id == property);
        (row && id)
            .then(|| position(method, parameter).or_else(single))
            .flatten()
    })
}

fn by_name(name: &str, ids: &[String]) -> Option<usize> {
    if !READS.iter().any(|verb| name.starts_with(verb)) {
        return None;
    }
    if name == "getOne" || name == "getById" {
        return Some(0);
    }
    let (_, properties) = name.split_once("By")?;
    let asks = |part: &str| {
        let named = |id: &str| {
            let rest = part
                .get(..id.len())
                .filter(|start| start.eq_ignore_ascii_case(id))
                .map(|_| &part[id.len()..]);
            let next = |rest: &str| rest.chars().next().is_none_or(char::is_uppercase);
            let other = |rest: &str| {
                let bare = rest.strip_prefix("Is").unwrap_or(rest);
                OTHERS.iter().any(|other| bare.starts_with(other))
            };
            rest.is_some_and(|rest| next(rest) && !other(rest))
        };
        named("Id") || ids.iter().any(|id| named(id))
    };
    properties.split("And").position(asks)
}
