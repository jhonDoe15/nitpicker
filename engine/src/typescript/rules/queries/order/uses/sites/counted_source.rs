//! `sites/counted-source.mts`: the subquery in `select({ n: count() }).from(rows)`, which reads no row of it.
use crate::typescript::rules::queries::chains::{Step, chain_steps, outermost_call};
use crate::typescript::rules::queries::order::uses::{first_argument, named};
use crate::typescript::rules::security_values::call_name;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use regex::Regex;
use std::sync::LazyLock;

const SOURCE_STEPS: [&str; 2] = ["from", "selectFrom"];
const COUNTING_STEPS: [&str; 7] = [
    "from",
    "selectFrom",
    "select",
    "execute",
    "executeTakeFirst",
    "executeTakeFirstOrThrow",
    "then",
];

static ROW_COUNT: LazyLock<Regex> = LazyLock::new(|| {
    let s = r"[\t\n\x0B\x0C\r\p{Z}\x{FEFF}]";
    let source = format!(
        r"(?i)^(?:[^=]*=>{s}*)?(?:[0-9A-Za-z_.()]+\.)?(?:count\({s}*\)|countAll(?:<[^>]*>)?\({s}*\)|sql(?:<[^>]*>)?`{s}*count\({s}*\*{s}*\)(?:::[0-9A-Za-z_]+)?{s}*`)(?:\.(?:as|mapWith)\([^()]*\))*$"
    );
    Regex::new(&source).expect("pattern")
});

fn selected(argument: Node) -> Vec<Node> {
    if !argument.is("ObjectExpression") {
        return vec![argument];
    }
    let properties = argument.nodes("properties").into_iter();
    properties
        .map(|property| {
            property
                .node("value")
                .filter(|_| property.is("Property"))
                .unwrap_or(property)
        })
        .collect()
}

fn counts_rows(scopes: &Scopes, steps: &[Step]) -> bool {
    let selections = steps
        .iter()
        .filter(|step| named(step, &["select"]))
        .flat_map(|step| step.call.nodes("arguments"));
    let selected: Vec<Node> = selections.flat_map(selected).collect();
    !selected.is_empty() && selected.iter().all(|node| ROW_COUNT.is_match(scopes.source(*node)))
}

/// `isCountedSource`.
pub fn is_counted_source(scopes: &Scopes, site: Node) -> bool {
    let call = site
        .parent()
        .filter(|call| call.is("CallExpression") && first_argument(*call) == Some(site));
    let Some(call) = call.filter(|call| call_name(*call).is_some_and(|name| SOURCE_STEPS.contains(&name.as_str())))
    else {
        return false;
    };
    let steps = chain_steps(outermost_call(call)).steps;
    steps.iter().all(|step| named(step, &COUNTING_STEPS)) && counts_rows(scopes, &steps)
}
