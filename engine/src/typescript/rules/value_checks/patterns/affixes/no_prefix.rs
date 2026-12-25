//! `no-prefix-without-boundary`: a `startsWith` or `endsWith` on a path, route, package or host without a separator.
use super::boundaries::{ends_with_boundary, starts_with_boundary};
use super::names::{cooked, is_directory_name, is_host_name, is_location_name, is_prefix_name, name_text, unwrapped};
use super::writes::resolve_constant;
use crate::typescript::rules::Context;
use crate::typescript::rules::patterns::syntax::string_value;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use crate::typescript::unicode::is_letter_or_number;
use regex::Regex;
use std::sync::LazyLock;

const RULE: &str = "no-prefix-without-boundary";
const PREFIX: &str = "A text prefix check also accepts siblings that only share the text (`/foo` matches `/foobar`). Compare whole segments: `x === base || x.startsWith(`${base}/`)`, or use `path.relative`.";
const SUFFIX: &str = "A host suffix check also accepts `evilexample.com` for `example.com`. Compare `host === domain || host.endsWith(`.${domain}`)`.";
const ORIGIN: &str = "A URL prefix without a boundary also accepts `http://localhost.attacker.example`. Parse the value and compare `new URL(x).origin` or `hostname`.";
const COMPARISONS: &[&str] = &["===", "=="];
const LENGTH_COMPARISONS: &[&str] = &["===", "==", "!==", "!=", ">", ">=", "<", "<="];
const TRANSPARENT: &[&str] = &[
    "LogicalExpression",
    "UnaryExpression",
    "ChainExpression",
    "TSNonNullExpression",
];

static ORIGIN_ONLY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^https?://[^/]+$").expect("pattern"));
static PATH_SHAPED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:[/~@]|[A-Za-z0-9_.-]+/)").expect("pattern"));

#[derive(Clone, Copy, PartialEq)]
enum Method {
    StartsWith,
    EndsWith,
}

struct Env<'c, 'a, 's> {
    scopes: &'c Scopes<'a, 's>,
    text: &'a str,
}

impl<'s> Env<'_, '_, 's> {
    fn source(&self, node: Node) -> &str {
        &self.text[node.start() as usize..node.end() as usize]
    }

    fn same_text(&self, left: Node, right: Node) -> bool {
        self.source(left) == self.source(right)
    }

    fn literal_of(&self, node: Node<'s>) -> Option<String> {
        string_value(Some(resolve_constant(self.scopes, node)))
    }

    fn condition_root(&self, node: Node<'s>) -> Node<'s> {
        let mut current = node;
        while let Some(parent) = current.parent() {
            let test = parent.is("ConditionalExpression") && parent.node("test") == Some(current);
            if !(TRANSPARENT.contains(&parent.kind()) || test) {
                break;
            }
            current = parent;
        }
        current
    }

    fn compares_length(&self, node: Node, arg: Node) -> bool {
        let length = format!("{}.length", self.source(arg));
        let operator = node.text("operator");
        node.is("BinaryExpression")
            && operator
                .as_deref()
                .is_some_and(|operator| LENGTH_COMPARISONS.contains(&operator))
            && [node.node("left"), node.node("right")]
                .into_iter()
                .flatten()
                .any(|side| self.source(side).contains(&length))
    }

    fn is_leading_boundary_check(&self, node: Node<'s>, arg: Node<'s>) -> bool {
        let Some(callee) = node
            .node("callee")
            .map(unwrapped)
            .filter(|callee| callee.is("MemberExpression"))
        else {
            return false;
        };
        let Some(first) = node.nodes("arguments").first().copied() else {
            return false;
        };
        let property = callee
            .node("property")
            .filter(|property| property.is("Identifier") && property.name().as_deref() == Some("startsWith"));
        let object = callee.node("object");
        property.is_some()
            && object.is_some_and(|object| self.same_text(object, arg))
            && starts_with_boundary(self.scopes, first)
    }

    fn guards(&self, node: Node<'s>, call: Node<'s>, receiver: Node<'s>, arg: Node<'s>) -> bool {
        if self.compares_length(node, arg) {
            return true;
        }
        if node.is("BinaryExpression")
            && node
                .text("operator")
                .as_deref()
                .is_some_and(|operator| COMPARISONS.contains(&operator))
        {
            let (Some(left), Some(right)) = (node.node("left"), node.node("right")) else {
                return false;
            };
            return (self.same_text(left, receiver) && self.same_text(right, arg))
                || (self.same_text(left, arg) && self.same_text(right, receiver));
        }
        if node == call || !node.is("CallExpression") {
            return false;
        }
        if self.is_leading_boundary_check(node, arg) {
            return true;
        }
        let callee = node
            .node("callee")
            .map(unwrapped)
            .filter(|callee| callee.is("MemberExpression"));
        let other = node.nodes("arguments").first().copied();
        let (Some(callee), Some(other)) = (callee, other) else {
            return false;
        };
        let owner = callee
            .node("object")
            .is_some_and(|object| self.same_text(object, receiver));
        owner && self.source(other).contains(self.source(arg)) && ends_with_boundary(self.scopes, other)
    }

    fn is_guarded(&self, call: Node<'s>, receiver: Node<'s>, arg: Node<'s>) -> bool {
        let mut stack = vec![self.condition_root(call)];
        while let Some(node) = stack.pop() {
            if self.guards(node, call, receiver, arg) {
                return true;
            }
            stack.extend(node.children().into_iter().rev());
        }
        false
    }

    fn leading_text(&self, node: Node<'s>) -> Option<String> {
        let mut pending = vec![node];
        let mut index = 0;
        while index < pending.len() {
            let resolved = resolve_constant(self.scopes, pending[index]);
            index += 1;
            if resolved.is("TemplateLiteral") {
                return resolved.nodes("quasis").first().and_then(|quasi| cooked(*quasi));
            }
            if !(resolved.is("BinaryExpression") && resolved.text("operator").as_deref() == Some("+")) {
                return None;
            }
            let left = resolved.node("left")?;
            if let Some(literal) = self.literal_of(left) {
                return Some(literal);
            }
            pending.push(left);
        }
        None
    }

    fn starts_with_message(&self, receiver: Node<'s>, arg: Node<'s>) -> Option<&'static str> {
        if let Some(literal) = self.literal_of(arg) {
            return ORIGIN_ONLY.is_match(&literal).then_some(ORIGIN);
        }
        let built = self.leading_text(arg);
        if built.is_some_and(|built| PATH_SHAPED.is_match(&built)) && is_location_name(receiver) {
            return (!ends_with_boundary(self.scopes, arg)).then_some(PREFIX);
        }
        let named = is_directory_name(arg) || (is_prefix_name(arg) && is_directory_name(receiver));
        (named && !ends_with_boundary(self.scopes, arg)).then_some(PREFIX)
    }

    fn ends_with_message(&self, receiver: Node<'s>, arg: Node<'s>) -> Option<&'static str> {
        let literal = self.literal_of(arg);
        if literal
            .as_deref()
            .is_some_and(|literal| !literal.chars().any(is_letter_or_number))
        {
            return None;
        }
        let host_like = is_host_name(arg) || (is_host_name(receiver) && literal.is_some());
        (host_like && !starts_with_boundary(self.scopes, arg)).then_some(SUFFIX)
    }
}

fn affix_call(node: Node) -> Option<(Node, Method)> {
    let callee = unwrapped(node.node("callee")?);
    if !callee.is("MemberExpression") || node.nodes("arguments").len() != 1 || node.list("arguments").len() != 1 {
        return None;
    }
    let method = match name_text(callee)?.as_str() {
        "startsWith" => Method::StartsWith,
        "endsWith" => Method::EndsWith,
        _ => return None,
    };
    Some((callee.node("object")?, method))
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let env = Env {
        scopes,
        text: context.file.text,
    };
    let mut found = Vec::new();
    for node in view.nodes().filter(|node| node.is("CallExpression")) {
        let Some((receiver, method)) = affix_call(node) else {
            continue;
        };
        let Some(arg) = node
            .nodes("arguments")
            .first()
            .copied()
            .filter(|arg| !arg.is("SpreadElement"))
        else {
            continue;
        };
        let message = match method {
            Method::StartsWith => env.starts_with_message(receiver, arg),
            Method::EndsWith => env.ends_with_message(receiver, arg),
        };
        if let Some(message) = message.filter(|_| !env.is_guarded(node, receiver, arg)) {
            found.push((node.start(), node.end(), message));
        }
    }
    for (start, end, message) in found {
        context.report_range(RULE, start, Some(end), message.to_string());
    }
}
