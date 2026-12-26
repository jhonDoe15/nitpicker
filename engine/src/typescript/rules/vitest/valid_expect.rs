//! valid-expect.
use super::calls::{Calls, Dialect, Kind, MODIFIER_NAMES, Parsed};
use super::{Found, Place};
use crate::engine::nodes::highest;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::testing_library::nodes::{accessor, string_literal};
use serde_json::Value as Json;

const PROMISE_CHAIN_METHODS: [&str; 3] = ["catch", "finally", "then"];
/// Jest's `getParentIfThenified` knows `then` and `catch` only.
const JEST_PROMISE_CHAIN_METHODS: [&str; 2] = ["then", "catch"];

pub struct ValidExpect<'v> {
    rule: &'static str,
    dialect: Dialect,
    always_await: bool,
    async_matchers: Vec<String>,
    min_args: f64,
    max_args: f64,
    exceptions: Vec<(u32, u32)>,
    descriptors: Vec<(Node<'v>, bool)>,
}

/// A number as JavaScript prints it in a message.
fn number(value: f64) -> String {
    if value.fract() == 0.0 && value.abs() < 1e21 {
        format!("{}", value as i64)
    } else {
        value.to_string()
    }
}

fn plural(value: f64) -> &'static str {
    if value == 1.0 { "" } else { "s" }
}

fn top_most_member(node: Node) -> Node {
    highest(node, Node::parent, |parent, _| parent.is("MemberExpression"))
}
/// `findTopMostMatcherCallExpression`.
fn top_most_matcher_call(node: Node) -> Node {
    let mut current = node;
    let mut top = node;
    while let Some(parent) = current
        .parent()
        .filter(|parent| parent.is("MemberExpression") && parent.node("object") == Some(current))
    {
        let Some(property) = accessor(parent.node("property")) else {
            break;
        };
        if PROMISE_CHAIN_METHODS.contains(&property.as_str()) {
            break;
        }
        current = parent;
        if let Some(call) = current
            .parent()
            .filter(|call| call.is("CallExpression") && call.node("callee") == Some(current))
        {
            top = call;
            current = call;
        }
    }
    top
}

/// `getParentIfThenified`.
fn thenified<'v>(node: Node<'v>, methods: &[&str]) -> Node<'v> {
    let grand = node
        .parent()
        .and_then(|parent| parent.parent())
        .filter(|grand| grand.is("CallExpression"));
    let chained = grand.filter(|grand| {
        let callee = grand.node("callee").filter(|callee| callee.is("MemberExpression"));
        callee
            .and_then(|callee| accessor(callee.node("property")))
            .is_some_and(|method| methods.contains(&method.as_str()))
            && grand.parent().is_some()
    });
    chained.map_or(node, |grand| thenified(grand, methods))
}

/// `findPromiseCallExpressionNode`.
fn promise_call(node: Node) -> Option<Node> {
    let parent = node.parent()?;
    parent.parent()?;
    if !parent.is("CallExpression") && !parent.is("ArrayExpression") {
        return None;
    }
    let call = if parent.is("ArrayExpression") {
        parent
            .parent()
            .filter(|call| call.is("CallExpression"))
            .unwrap_or(parent)
    } else {
        parent
    };
    let callee = call
        .node("callee")
        .filter(|callee| call.is("CallExpression") && callee.is("MemberExpression"))?;
    (accessor(callee.node("object")).as_deref() == Some("Promise") && call.parent().is_some()).then_some(call)
}

fn acceptable_return(node: Node, allow_return: bool) -> bool {
    if allow_return && node.is("ReturnStatement") {
        return true;
    }
    if node.is("ConditionalExpression")
        && let Some(parent) = node.parent()
    {
        return acceptable_return(parent, allow_return);
    }
    node.is("ArrowFunctionExpression") || node.is("AwaitExpression")
}

impl<'v> ValidExpect<'v> {
    pub fn new(options: &[Json], dialect: Dialect, rule: &'static str) -> Self {
        let given = options.first();
        let field = |name: &str| given.and_then(|given| given.get(name));
        let async_matchers = match field("asyncMatchers").and_then(Json::as_array) {
            Some(list) => list.iter().filter_map(Json::as_str).map(str::to_string).collect(),
            None => vec!["toReject".to_string(), "toResolve".to_string()],
        };
        ValidExpect {
            rule,
            dialect,
            always_await: field("alwaysAwait").and_then(Json::as_bool).unwrap_or(false),
            async_matchers,
            min_args: field("minArgs").and_then(Json::as_f64).unwrap_or(1.0),
            max_args: field("maxArgs").and_then(Json::as_f64).unwrap_or(1.0),
            exceptions: Vec::new(),
            descriptors: Vec::new(),
        }
    }

    fn reason(&self, node: Node<'v>, reason: &str, found: &mut Found) {
        let reporting = match node.parent().filter(|parent| parent.is("MemberExpression")) {
            Some(parent) => match top_most_member(parent).node("property") {
                Some(property) => property,
                None => return,
            },
            None => node,
        };
        let message = match reason {
            "matcher-not-found" => "Expect must have a corresponding matcher call",
            "matcher-not-called"
                if accessor(Some(reporting)).is_some_and(|name| MODIFIER_NAMES.contains(&name.as_str())) =>
            {
                "Expect must have a corresponding matcher call"
            }
            "matcher-not-called" => "Matchers must be called to assert",
            _ => "Expect has an unknown modifier",
        };
        found.push((
            self.rule,
            Place::Range(reporting.start(), reporting.end()),
            message.to_string(),
        ));
    }

    pub fn call(&mut self, node: Node<'v>, calls: &mut Calls<'_, '_, 'v>, found: &mut Found) {
        let Some(parsed) = calls.with_reason(node) else { return };
        let call = match &*parsed {
            Parsed::Reason(reason) => return self.reason(node, reason, found),
            Parsed::Call(call) if call.kind == Kind::Expect => call,
            Parsed::Call(_) => return,
        };
        let Some(expect) = call.expect_call else { return };
        let arguments = expect.nodes("arguments");
        let count = arguments.len() as f64;
        if count < self.min_args
            && let Some(callee) = expect.node("callee")
        {
            let message = format!(
                "Expect requires at least {} argument{}",
                number(self.min_args),
                plural(self.min_args)
            );
            found.push((self.rule, Place::AfterCallee(expect.start(), callee.end()), message));
        }
        if count > self.max_args {
            if self.dialect == Dialect::Vitest
                && let [_, second] = arguments.as_slice()
            {
                let string = string_literal(Some(*second)).is_some();
                let options_argument = matches!(call.expect_api.as_deref(), Some("poll" | "element"));
                if string || second.is("TemplateLiteral") || options_argument {
                    return;
                }
            }
            let (Some(first), Some(last)) = (arguments.get(self.max_args as usize), arguments.last()) else {
                return;
            };
            let message = format!(
                "Expect takes at most {} argument{}",
                number(self.max_args),
                plural(self.max_args)
            );
            found.push((self.rule, Place::PastEnd(first.start(), last.end()), message));
        }
        let Some(matcher) = call.matcher else { return };
        let Some(matcher_call) = matcher
            .parent()
            .and_then(|member| member.parent())
            .filter(|call| call.is("CallExpression"))
        else {
            return;
        };
        let jest = self.dialect == Dialect::Jest;
        let parent_node = if jest {
            matcher_call
        } else {
            top_most_matcher_call(matcher_call)
        };
        let promised = call
            .modifiers
            .iter()
            .any(|modifier| matches!(accessor(Some(*modifier)).as_deref(), Some("resolves" | "rejects")));
        let awaited = promised || accessor(Some(matcher)).is_some_and(|name| self.async_matchers.contains(&name));
        let Some(parent) = parent_node.parent().filter(|_| awaited) else {
            return;
        };
        let in_array = parent.is("ArrayExpression");
        let target = thenified(
            parent_node,
            if jest {
                &JEST_PROMISE_CHAIN_METHODS
            } else {
                &PROMISE_CHAIN_METHODS
            },
        );
        let last = promise_call(target).unwrap_or(target);
        let key = (last.start(), last.end());
        if let Some(holder) = last.parent()
            && !acceptable_return(holder, !self.always_await)
            && !self.exceptions.contains(&key)
        {
            self.descriptors.push((last, last == target));
            if in_array {
                self.exceptions.push(key);
            }
        }
    }

    pub fn exit_program(&self, found: &mut Found) {
        let returned = if self.always_await { "" } else { " or returned" };
        for (node, plain) in &self.descriptors {
            let message = if *plain {
                format!("Async assertions must be awaited{returned}")
            } else {
                format!("Promises which return async assertions must be awaited{returned}")
            };
            found.push((self.rule, Place::Range(node.start(), node.end()), message));
        }
    }
}
