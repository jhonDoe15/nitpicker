//! Whether an expression or a callback can run fewer times, or in another order, without anyone noticing: it writes
//! nothing, waits for nothing, runs no code that cannot be read, and in the strict reading cannot throw either.
//! Only the kinds of code listed here count as silent.
mod calls;
mod kinds;
mod members;

use super::Facts;
use super::conditions::{Callback, callback_of, is_plain_object};
use super::origins::{hides_missing, takes_missing};
use crate::typescript::rules::support::nodes::sole_result;
use crate::typescript::rules::support::view::Node;

/// How many functions of the file a callback is followed through.
const HOPS: u8 = 3;
const ANY_OPERANDS: [&str; 2] = ["===", "!=="];
const LOOSE: [&str; 2] = ["==", "!="];
const ARITHMETIC: [&str; 16] = [
    "<", "<=", ">", ">=", "+", "-", "*", "/", "%", "**", "&", "|", "^", "<<", ">>", ">>>",
];

fn is_optional_chain(node: Node) -> bool {
    std::iter::successors(Some(node), |current| {
        current.node("object").or_else(|| current.node("callee"))
    })
    .any(|link| link.flag("optional"))
}

#[derive(Clone, Copy)]
pub struct Reader<'a> {
    facts: Facts<'a>,
    may_throw: bool,
    hops: u8,
}

impl<'a> Reader<'a> {
    pub fn strict(facts: Facts<'a>) -> Reader<'a> {
        Reader {
            facts,
            may_throw: false,
            hops: HOPS,
        }
    }

    pub fn may_throw(facts: Facts<'a>) -> Reader<'a> {
        Reader {
            facts,
            may_throw: true,
            hops: HOPS,
        }
    }

    /// Whether a callback runs silently. One whose code is not in the file counts as not silent.
    pub fn is_silent_callback(&self, node: Node<'a>) -> bool {
        match callback_of(self.facts, node) {
            Some(Callback::Truthy) => true,
            Some(Callback::Function(function)) => {
                let is_given_missing = function != node && !self.may_throw && takes_missing(self.facts, node);
                !is_given_missing && self.runs_silently(function)
            }
            None => false,
        }
    }

    fn runs_silently(&self, function: Node<'a>) -> bool {
        let own_this =
            !function.is("ArrowFunctionExpression") && function.subtree().any(|node| node.is("ThisExpression"));
        let parameters = function.nodes("params").iter().all(|parameter| self.takes(*parameter));
        let opens = |parameter: &Node| parameter.is("ObjectPattern");
        let opens_missing =
            !self.may_throw && function.nodes("params").iter().any(opens) && takes_missing(self.facts, function);
        !own_this && parameters && !opens_missing && sole_result(function).is_some_and(|result| self.reads(result))
    }

    /// Whether the value of an expression is worked out silently.
    pub fn reads(&self, node: Node<'a>) -> bool {
        match node.kind() {
            "Identifier" | "Literal" | "ThisExpression" => true,
            "ChainExpression" | "TSNonNullExpression" | "TSSatisfiesExpression" => {
                node.node("expression").is_some_and(|inner| self.reads(inner))
            }
            "TemplateLiteral" => node
                .nodes("expressions")
                .into_iter()
                .all(|part| self.reads(part) && self.is_primitive(part)),
            "LogicalExpression" => self.reads_all(node, &["left", "right"]),
            "ConditionalExpression" => self.reads_all(node, &["test", "consequent", "alternate"]),
            "UnaryExpression" => self.reads_unary(node),
            "BinaryExpression" => self.reads_all(node, &["left", "right"]) && self.compares(node),
            "MemberExpression" => self.reads_member(node),
            "CallExpression" => self.reads_call(node),
            _ => false,
        }
    }

    fn reads_all(&self, node: Node<'a>, keys: &[&str]) -> bool {
        keys.iter()
            .all(|key| node.node(key).is_some_and(|part| self.reads(part)))
    }

    fn reads_unary(&self, node: Node<'a>) -> bool {
        let Some(argument) = node.node("argument").filter(|argument| self.reads(*argument)) else {
            return false;
        };
        match node.text("operator").as_deref() {
            Some("!" | "typeof" | "void") => true,
            Some("-" | "+" | "~") => self.is_number(argument),
            _ => false,
        }
    }

    /// Operators other than `===` turn an object into a primitive, which can run its own code, and throw on a mix of
    /// bigint and number.
    fn compares(&self, node: Node<'a>) -> bool {
        let (Some(operator), Some(left), Some(right)) = (node.text("operator"), node.node("left"), node.node("right"))
        else {
            return false;
        };
        let operator = operator.as_ref();
        if ANY_OPERANDS.contains(&operator) {
            return true;
        }
        if LOOSE.contains(&operator) {
            return left.is_null_value()
                || right.is_null_value()
                || (self.is_primitive(left) && self.is_primitive(right));
        }
        if operator == "in" {
            return self.is_primitive(left) && self.is_there(right) && is_plain_object(self.facts, right);
        }
        ARITHMETIC.contains(&operator)
            && ((self.is_number(left) && self.is_number(right)) || (self.is_text(left) && self.is_text(right)))
    }

    /// Whether an object is worked out silently and is there.
    fn is_there(&self, object: Node<'a>) -> bool {
        self.reads(object) && (self.may_throw || !(hides_missing(self.facts, object) || is_optional_chain(object)))
    }

    /// The same for the object of a member read or a method call, which `?.` lets be missing.
    fn is_present(&self, member: Node<'a>, object: Node<'a>) -> bool {
        if member.flag("optional") {
            self.reads(object)
        } else {
            self.is_there(object)
        }
    }
}
