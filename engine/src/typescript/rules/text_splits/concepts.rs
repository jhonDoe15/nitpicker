//! TypeScript's side of the shared rule concepts (`crate::context::concepts`): `no-host-port-colon-split` and
//! `no-newline-only-line-split`, with their answers over the ESTree view and their API names.
use super::{plain_member, regex_of, scope_text, source, unchained};
use crate::context::concepts::{Call, Syntax, host_port, newline_split};
use crate::typescript::rules::Context;
use crate::typescript::rules::queries::js_patterns::js_pattern;
use crate::typescript::rules::security_values::{member_name, resolve_constant};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::{Node, Value, View};
use crate::typescript::rules::urls::values::{quasi_text, string_value};
use regex::Regex;
use std::borrow::Cow;
use std::sync::LazyLock;

const HOST_PORT_RULE: &str = "no-host-port-colon-split";
const HOST_PORT_MESSAGE: &str = "Do not cut a host and port at `:`. An IPv6 literal (`[::1]:3000`) has colons of its own, so the host becomes `[` and the port is lost or wrong. Parse it with `new URL(`http://${host}`)` and read `hostname` and `port`, or cut after the closing bracket. A value that is known not to be an IPv6 address takes an exception.";
const NEWLINE_RULE: &str = "no-newline-only-line-split";
const NEWLINE_MESSAGE: &str = "Split on every line terminator: `text.split(/\\r\\n|\\r|\\n/)` (`/\\r?\\n/` when only CRLF and LF matter), or normalise the line endings once where the file is read. Splitting only on `\"\\n\"` leaves a `\\r` on every line of a CRLF file, so comparisons, regular expressions and code frames are off, and text that uses `\\r` is not split at all. Text the program generated itself is fine.";
const FILE_READERS: [&str; 4] = ["readFile", "readFileSync", "readTextFile", "readTextFileSync"];
const TEXT_STEPS: [&str; 4] = ["toString", "trim", "trimEnd", "trimStart"];

static HOST_PORT_AWARE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"isIPv6|ipv6|IPv6|['"`]\[['"`]|['"`]\]['"`]"#).expect("pattern"));
static NEWLINE_AWARE: LazyLock<Regex> = LazyLock::new(|| js_pattern(r"\\r|\\u2028|EOL|splitlines|\blines\(", false));
static COMMENT: LazyLock<Regex> = LazyLock::new(|| Regex::new("(?i)comment").expect("pattern"));

const HOST_PORT: host_port::Table = host_port::Table {
    header_readers: &["get", "header", "getHeader"],
    header_holder: Some("headers"),
    authority_getters: &[],
    slicers: &["slice", "substring", "substr"],
    aware: &HOST_PORT_AWARE,
};

const NEWLINE_SPLIT: newline_split::Table = newline_split::Table {
    newline: "\n",
    search_arguments: None,
    comment: Some(("value", &COMMENT)),
    max_values: 8,
    aware: &NEWLINE_AWARE,
};

struct TypeScript<'c, 'a, 'r, 's, 'v> {
    context: &'c Context<'a, 'r>,
    view: &'v View,
    scopes: &'c Scopes<'s, 'v>,
}

fn callee_name(call: Node) -> Option<String> {
    let callee = call.node("callee")?;
    if callee.is("Identifier") {
        return callee.name().map(Cow::into_owned);
    }
    let property = callee
        .node("property")
        .filter(|property| callee.is("MemberExpression") && property.is("Identifier"))?;
    property.name().map(Cow::into_owned)
}

fn is_bun_file_text(call: Node) -> bool {
    let Some(callee) = call.node("callee").filter(|callee| callee.is("MemberExpression")) else {
        return false;
    };
    let text = callee
        .node("property")
        .is_some_and(|property| property.is("Identifier") && property.name().as_deref() == Some("text"));
    let Some(file) = callee
        .node("object")
        .map(unchained)
        .filter(|file| text && file.is("CallExpression"))
    else {
        return false;
    };
    let owner = file
        .node("callee")
        .filter(|callee| callee.is("MemberExpression"))
        .and_then(|callee| callee.node("object"));
    owner.is_some_and(|owner| owner.is("Identifier") && matches!(owner.name().as_deref(), Some("Bun" | "Deno")))
}

impl<'v> Syntax for TypeScript<'_, '_, '_, '_, 'v> {
    type Node = Node<'v>;

    fn calls(&self) -> Vec<Call<Node<'v>>> {
        self.view.nodes().filter_map(|node| self.call(node)).collect()
    }

    fn call(&self, node: Node<'v>) -> Option<Call<Node<'v>>> {
        let (receiver, method) = node
            .node("callee")
            .filter(|_| node.is("CallExpression"))
            .and_then(plain_member)?;
        Some(Call {
            node,
            receiver,
            method,
            arguments: node.nodes("arguments"),
        })
    }

    fn variable(&self, node: Node<'v>) -> Option<String> {
        node.is("Identifier")
            .then(|| node.name().unwrap_or_default().into_owned())
    }

    fn getter(&self, node: Node<'v>) -> Option<String> {
        self.call(node)
            .filter(|call| call.arguments.is_empty())
            .map(|call| call.method)
    }

    fn member(&self, node: Node<'v>) -> Option<(Option<Node<'v>>, String)> {
        node.is("MemberExpression")
            .then(|| (node.node("object"), member_name(node).unwrap_or_default()))
    }

    fn property(&self, node: Node<'v>) -> Option<(Node<'v>, String)> {
        plain_member(node)
    }

    fn unwrap(&self, node: Node<'v>) -> Node<'v> {
        unchained(node)
    }

    fn resolve(&self, node: Node<'v>) -> Option<Node<'v>> {
        resolve_constant(self.scopes, Some(node))
    }

    fn bindings(&self, _node: Node<'v>) -> Vec<Node<'v>> {
        Vec::new()
    }

    fn literal(&self, node: Node<'v>) -> Option<String> {
        let text = node.is("Literal") && matches!(node.get("value"), Value::Text(..));
        text.then(|| string_value(Some(node))).flatten()
    }

    fn constant(&self, node: Node<'v>) -> Option<String> {
        string_value(resolve_constant(self.scopes, Some(node)))
    }

    fn newline_pattern(&self, node: Node<'v>) -> bool {
        if node.is("Literal") {
            return regex_of(node).is_some_and(|regex| {
                regex.text("pattern").as_deref() == Some("\\n") && regex.text("flags").as_deref() == Some("")
            });
        }
        node.is("TemplateLiteral") && node.nodes("expressions").is_empty() && quasi_text(node, 0) == "\n"
    }

    fn header_call(&self, node: Node<'v>) -> Option<(String, Vec<String>)> {
        if !node.is("CallExpression") {
            return None;
        }
        let callee = node.node("callee").filter(|callee| callee.is("MemberExpression"));
        let method = callee.and_then(member_name).unwrap_or_default();
        let first = node.list("arguments").first().copied().flatten();
        Some((method, vec![string_value(first).unwrap_or_default()]))
    }

    fn same(&self, first: Node<'v>, second: Node<'v>) -> bool {
        source(self.context, first) == source(self.context, second)
    }

    fn reads_file(&self, node: Node<'v>) -> bool {
        node.is("CallExpression")
            && (callee_name(node).is_some_and(|name| FILE_READERS.contains(&name.as_str())) || is_bun_file_text(node))
    }

    fn text_step(&self, node: Node<'v>) -> Option<Node<'v>> {
        if node.is("AwaitExpression") {
            return node.node("argument");
        }
        let callee = node
            .node("callee")
            .filter(|callee| node.is("CallExpression") && callee.is("MemberExpression"))?;
        let property = callee.node("property").filter(|property| property.is("Identifier"))?;
        TEXT_STEPS
            .contains(&property.name()?.as_ref())
            .then(|| callee.node("object"))
            .flatten()
    }

    fn unit_mentions(&self, node: Node<'v>, aware: &Regex) -> bool {
        aware.is_match(scope_text(self.context, node))
    }
}

type Find = for<'c, 'a, 'r, 's, 'v> fn(&TypeScript<'c, 'a, 'r, 's, 'v>) -> Vec<Node<'v>>;

fn report(context: &mut Context, rule: &'static str, message: &str, find: Find) {
    let Some((view, scopes)) = context.estree else { return };
    let found: Vec<(u32, u32)> = find(&TypeScript { context, view, scopes })
        .into_iter()
        .map(|node| (node.start(), node.end()))
        .collect();
    for (start, end) in found {
        context.report_range(rule, start, Some(end), message.to_string());
    }
}

pub fn host_port_split(context: &mut Context) {
    report(context, HOST_PORT_RULE, HOST_PORT_MESSAGE, |syntax| {
        host_port::find(syntax, &HOST_PORT)
    });
}

pub fn newline_only_split(context: &mut Context) {
    report(context, NEWLINE_RULE, NEWLINE_MESSAGE, |syntax| {
        newline_split::find(syntax, &NEWLINE_SPLIT)
    });
}
