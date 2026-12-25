//! `no-unanchored-affix-replace`: a string pattern in `replace` that strips a suffix or prefix anywhere in the value.
use super::names::{cooked, is_directory_name, name_text, unwrapped};
use super::writes::resolve_constant;
use crate::typescript::rules::Context;
use crate::typescript::rules::patterns::syntax::string_value;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use regex::Regex;
use std::sync::LazyLock;

const RULE: &str = "no-unanchored-affix-replace";
const SUFFIX: &str = "A string pattern replaces the first occurrence anywhere, so `blog.git.io` loses its `.git`. Anchor it: `name.replace(/\\.git$/, \"\")`, or `endsWith` and `slice`.";
const PREFIX: &str = "A string pattern replaces the first occurrence anywhere, not the leading part. Check `startsWith` and `slice`, use an anchored pattern, or set the field on the parsed URL.";
const URL_PARTS: &[&str] = &["port", "host", "hostname", "pathname", "origin"];
const WORKING_DIRECTORIES: &[&str] = &["homedir", "cwd"];
const TRANSPARENT: &[&str] = &[
    "LogicalExpression",
    "UnaryExpression",
    "ChainExpression",
    "TSNonNullExpression",
    "ConditionalExpression",
    "IfStatement",
];
const STATEMENT_STEPS: &[&str] = &[
    "BlockStatement",
    "ReturnStatement",
    "ExpressionStatement",
    "VariableDeclaration",
    "VariableDeclarator",
    "AssignmentExpression",
];
const FUNCTIONS: &[&str] = &["ArrowFunctionExpression", "FunctionExpression", "FunctionDeclaration"];

static SUFFIX_PATTERN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^\.[a-z0-9]{1,8}$").expect("pattern"));

fn is_regular_expression(node: Node) -> bool {
    let constructed = node.is("NewExpression")
        && node
            .node("callee")
            .is_some_and(|callee| callee.is("Identifier") && callee.name().as_deref() == Some("RegExp"));
    (node.is("Literal")
        && node.has("regex")
        && node.get("regex") != crate::typescript::rules::support::view::Value::Null)
        || constructed
}

fn is_prefix_value(node: Node) -> bool {
    let Some(name) = name_text(node) else { return false };
    if node.is("Literal") {
        return false;
    }
    if node.is("CallExpression") {
        return WORKING_DIRECTORIES.contains(&name.as_str());
    }
    (node.is("MemberExpression") && URL_PARTS.contains(&name.as_str())) || is_directory_name(node)
}

fn enclosing_if(node: Node) -> Option<Node> {
    let mut current = node.parent();
    while let Some(item) = current {
        if !STATEMENT_STEPS.contains(&item.kind()) {
            return item.is("IfStatement").then_some(item);
        }
        current = item.parent();
    }
    None
}

fn guard_root(node: Node) -> Node {
    let mut current = node;
    while let Some(parent) = current.parent().filter(|parent| TRANSPARENT.contains(&parent.kind())) {
        current = parent;
    }
    if current.is("IfStatement") {
        current
    } else {
        enclosing_if(current).unwrap_or(current)
    }
}

fn callback_receiver(function: Node) -> Option<Node> {
    let call = function.parent().filter(|call| call.is("CallExpression"))?;
    let callee = call.node("callee").filter(|callee| callee.is("MemberExpression"))?;
    call.nodes("arguments")
        .contains(&function)
        .then(|| callee.node("object"))
        .flatten()
}

fn guard_roots(call: Node) -> Vec<Node> {
    let mut roots = vec![guard_root(call)];
    let mut current = Some(call);
    while let Some(item) = current {
        if FUNCTIONS.contains(&item.kind()) {
            roots.extend(callback_receiver(item));
        }
        current = item.parent();
    }
    roots
}

struct Env<'c, 'a, 's> {
    scopes: &'c Scopes<'a, 's>,
    text: &'a str,
}

impl<'s> Env<'_, '_, 's> {
    fn source(&self, node: Node) -> &str {
        &self.text[node.start() as usize..node.end() as usize]
    }

    fn ends_with_text(&self, receiver: Node<'s>, pattern: Node<'s>) -> bool {
        let suffix = string_value(Some(resolve_constant(self.scopes, pattern)));
        let built = resolve_constant(self.scopes, receiver);
        let tail = match built.kind() {
            "TemplateLiteral" => built.nodes("quasis").last().and_then(|quasi| cooked(*quasi)),
            "BinaryExpression" if built.text("operator").as_deref() == Some("+") => string_value(built.node("right")),
            _ => None,
        };
        matches!((suffix, tail), (Some(suffix), Some(tail)) if tail.ends_with(&suffix))
    }

    fn is_guarded(&self, call: Node<'s>, pattern: Node<'s>) -> bool {
        let text = self.source(pattern);
        guard_roots(call).into_iter().any(|root| {
            let mut stack = vec![root];
            while let Some(node) = stack.pop() {
                if node != call && node.is("CallExpression") && self.checks(node, text) {
                    return true;
                }
                stack.extend(node.children().into_iter().rev());
            }
            false
        })
    }

    fn checks(&self, node: Node, text: &str) -> bool {
        let Some(callee) = node
            .node("callee")
            .map(unwrapped)
            .filter(|callee| callee.is("MemberExpression"))
        else {
            return false;
        };
        let named = name_text(callee).is_some_and(|name| name == "startsWith" || name == "endsWith");
        let first = node.nodes("arguments").first().copied();
        named && first.is_some_and(|first| self.source(first) == text)
    }

    fn message_for(&self, pattern: Node<'s>, replacement: Node<'s>) -> Option<&'static str> {
        match string_value(Some(resolve_constant(self.scopes, pattern))) {
            Some(literal) => (SUFFIX_PATTERN.is_match(&literal)
                && string_value(Some(replacement)).as_deref() == Some(""))
            .then_some(SUFFIX),
            None => is_prefix_value(pattern).then_some(PREFIX),
        }
    }
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let env = Env {
        scopes,
        text: context.file.text,
    };
    let mut found = Vec::new();
    for node in view.nodes().filter(|node| node.is("CallExpression")) {
        let Some(callee) = node
            .node("callee")
            .map(unwrapped)
            .filter(|callee| callee.is("MemberExpression"))
        else {
            continue;
        };
        let arguments = node.list("arguments");
        let [Some(pattern), Some(replacement)] = arguments.as_slice() else {
            continue;
        };
        if name_text(callee).as_deref() != Some("replace")
            || pattern.is("SpreadElement")
            || replacement.is("SpreadElement")
            || is_regular_expression(resolve_constant(scopes, *pattern))
        {
            continue;
        }
        let Some(message) = env.message_for(*pattern, *replacement) else {
            continue;
        };
        let Some(receiver) = callee.node("object") else {
            continue;
        };
        if !env.ends_with_text(receiver, *pattern) && !env.is_guarded(node, *pattern) {
            found.push((node.start(), node.end(), message));
        }
    }
    for (start, end, message) in found {
        context.report_range(RULE, start, Some(end), message.to_string());
    }
}
