//! A host or authority cut at `:` to read the host and the port, which cuts an IPv6 literal apart.
use super::{Call, Syntax};
use regex::Regex;
use std::sync::LazyLock;

const SEPARATOR: &str = ":";
const MAX_SPLIT_ARGUMENTS: usize = 2;

static HOST_NAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:host|hostname|authority|origin|[a-z0-9]+Host)$").expect("pattern"));
static HOST_HEADER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(?:host|x-forwarded-host|:authority)$").expect("pattern"));

pub struct Table {
    pub header_readers: &'static [&'static str],
    /// The member whose own members are headers.
    pub header_holder: Option<&'static str>,
    pub authority_getters: &'static [&'static str],
    pub slicers: &'static [&'static str],
    pub aware: &'static LazyLock<Regex>,
}

fn is_header_read<S: Syntax>(syntax: &S, table: &Table, node: S::Node) -> bool {
    if let Some((method, headers)) = syntax.header_call(node) {
        return table.header_readers.contains(&method.as_str())
            && headers.iter().any(|header| HOST_HEADER.is_match(header));
    }
    let Some(holder) = table.header_holder else {
        return false;
    };
    syntax.member(node).is_some_and(|(owner, name)| {
        HOST_HEADER.is_match(&name)
            && owner
                .and_then(|owner| syntax.member(syntax.unwrap(owner)))
                .is_some_and(|(_, owner)| owner == holder)
    })
}

fn is_host<S: Syntax>(syntax: &S, table: &Table, node: S::Node) -> bool {
    let value = syntax.unwrap(node);
    if let Some(name) = syntax.variable(value) {
        return HOST_NAME.is_match(&name);
    }
    let named = syntax.member(value).is_some_and(|(_, name)| HOST_NAME.is_match(&name));
    let getter = syntax
        .getter(value)
        .is_some_and(|method| table.authority_getters.contains(&method.as_str()));
    named || getter || is_header_read(syntax, table, value)
}

fn splits_host<S: Syntax>(syntax: &S, table: &Table, call: &Call<S::Node>) -> bool {
    call.method == "split"
        && (1..=MAX_SPLIT_ARGUMENTS).contains(&call.arguments.len())
        && syntax.constant(call.arguments[0]).as_deref() == Some(SEPARATOR)
        && is_host(syntax, table, call.receiver)
}

fn finds_colon_in<S: Syntax>(syntax: &S, node: S::Node, receiver: S::Node) -> bool {
    syntax
        .resolve(node)
        .and_then(|value| syntax.call(value))
        .is_some_and(|search| {
            search.method == "indexOf"
                && search
                    .arguments
                    .first()
                    .is_some_and(|first| syntax.literal(*first).as_deref() == Some(SEPARATOR))
                && syntax.same(search.receiver, receiver)
        })
}

fn slices_host<S: Syntax>(syntax: &S, table: &Table, call: &Call<S::Node>) -> bool {
    table.slicers.contains(&call.method.as_str())
        && is_host(syntax, table, call.receiver)
        && call
            .arguments
            .iter()
            .any(|argument| finds_colon_in(syntax, *argument, call.receiver))
}

pub fn find<S: Syntax>(syntax: &S, table: &Table) -> Vec<S::Node> {
    syntax
        .calls()
        .into_iter()
        .filter(|call| splits_host(syntax, table, call) || slices_host(syntax, table, call))
        .filter(|call| !syntax.unit_mentions(call.node, table.aware))
        .map(|call| call.node)
        .collect()
}
