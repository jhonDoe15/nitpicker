//! `no-host-port-colon-split`: a host or authority cut at `:` to read the host and the port. Ported from
//! `no-host-port-colon-split.mts` and `host-sources.mts`.
use super::{is_string, plain_member, scope_text, source, split_call_of, unchained};
use crate::typescript::rules::Context;
use crate::typescript::rules::security_values::{member_name, resolve_constant};
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::urls::values::string_value;
use regex::Regex;
use std::sync::LazyLock;

const RULE: &str = "no-host-port-colon-split";
const MESSAGE: &str = "Do not cut a host and port at `:`. An IPv6 literal (`[::1]:3000`) has colons of its own, so the host becomes `[` and the port is lost or wrong. Parse it with `new URL(`http://${host}`)` and read `hostname` and `port`, or cut after the closing bracket. A value that is known not to be an IPv6 address takes an exception.";
const SLICERS: [&str; 3] = ["slice", "substring", "substr"];
const HEADER_READERS: [&str; 3] = ["get", "header", "getHeader"];

static IPV6_AWARE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"isIPv6|ipv6|IPv6|['"`]\[['"`]|['"`]\]['"`]"#).expect("pattern"));
static HOST_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:host|hostname|authority|origin|[a-z0-9]+Host)$").expect("pattern"));
static HOST_HEADER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(?:host|x-forwarded-host|:authority)$").expect("pattern"));

fn is_host_header_read(node: Node) -> bool {
    if node.is("CallExpression") {
        let callee = node.node("callee").filter(|callee| callee.is("MemberExpression"));
        let name = node.list("arguments").first().copied().flatten();
        let header = string_value(name).unwrap_or_default();
        return callee.is_some_and(|callee| member_name(callee).is_some_and(|reader| HEADER_READERS.contains(&reader.as_str()))) && HOST_HEADER.is_match(&header);
    }
    if !node.is("MemberExpression") {
        return false;
    }
    let holder = node.node("object").map(unchained);
    HOST_HEADER.is_match(&member_name(node).unwrap_or_default())
        && holder.is_some_and(|holder| holder.is("MemberExpression") && member_name(holder).as_deref() == Some("headers"))
}

/// `isHostValue`: a value named as a host, or a read of the `Host` header.
fn is_host_value(node: Node) -> bool {
    let value = unchained(node);
    if value.is("Identifier") {
        return HOST_NAME.is_match(&value.name().unwrap_or_default());
    }
    if value.is("MemberExpression") && HOST_NAME.is_match(&member_name(value).unwrap_or_default()) {
        return true;
    }
    is_host_header_read(value)
}

fn is_first_colon_call(node: Node) -> bool {
    let first = node.list("arguments").first().copied().flatten();
    node.node("callee").and_then(plain_member).is_some_and(|(_, name)| name == "indexOf") && is_string(first, ":")
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let mut found = Vec::new();
    for node in view.nodes().filter(|node| node.is("CallExpression")) {
        let reported = match split_call_of(scopes, node) {
            Some(split) if split.separator == ":" && is_host_value(split.receiver) => true,
            _ => node.node("callee").and_then(plain_member).is_some_and(|(object, name)| {
                SLICERS.contains(&name.as_str())
                    && is_host_value(object)
                    && node.nodes("arguments").into_iter().filter_map(|argument| resolve_constant(scopes, Some(argument))).any(|argument| {
                        let searched = argument.node("callee").and_then(plain_member);
                        argument.is("CallExpression") && is_first_colon_call(argument) && searched.is_some_and(|(searched, _)| source(context, searched) == source(context, object))
                    })
            }),
        };
        if reported && !IPV6_AWARE.is_match(scope_text(context, node)) {
            found.push((node.start(), node.end()));
        }
    }
    for (start, end) in found {
        context.report_range(RULE, start, Some(end), MESSAGE.to_string());
    }
}
