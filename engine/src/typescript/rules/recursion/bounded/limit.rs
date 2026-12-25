//! Whether a call only runs while a counter is below a fixed limit: `recursion/fixed-limit.mts`.
use crate::typescript::rules::patterns::syntax::resolve_constant;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::{Node, Value};
use oxc_semantic::SymbolId;

/// The largest fixed depth that counts as a bound: a deeper recursion is a loop in disguise.
const MAX_DEPTH: f64 = 500.0;
const LEAVING: [&str; 4] = [
    "ReturnStatement",
    "ThrowStatement",
    "ContinueStatement",
    "BreakStatement",
];

pub struct Limit<'v, 'a> {
    pub scopes: &'v Scopes<'a, 'v>,
    pub counter: SymbolId,
}

fn mirrored(operator: &str) -> &str {
    match operator {
        ">" => "<",
        ">=" => "<=",
        "<" => ">",
        "<=" => ">=",
        same => same,
    }
}

fn leaves(statement: Option<Node>) -> bool {
    let last = statement.and_then(|statement| {
        if statement.is("BlockStatement") {
            statement.nodes("body").pop()
        } else {
            Some(statement)
        }
    });
    last.is_some_and(|last| LEAVING.contains(&last.kind()))
}

impl<'v> Limit<'v, '_> {
    fn whole_number(&self, node: Node<'v>) -> Option<f64> {
        let value = resolve_constant(self.scopes, node);
        match value.get("value") {
            Value::Number(number) if value.is("Literal") && number.fract() == 0.0 => Some(number),
            _ => None,
        }
    }

    fn is_counter(&self, node: Node<'v>) -> bool {
        node.is("Identifier") && self.scopes.variable_named(node) == Some(self.counter)
    }

    /// How far a value lies above the counter: 0 for `depth`, 1 for `depth + 1`.
    pub fn step_from(&self, node: Node<'v>) -> Option<f64> {
        if self.is_counter(node) {
            return Some(0.0);
        }
        if !node.is("BinaryExpression") || node.text("operator")? != "+" {
            return None;
        }
        let (left, right) = (node.node("left")?, node.node("right")?);
        let step = match (self.is_counter(left), self.is_counter(right)) {
            (true, false) => right,
            (false, true) => left,
            _ => return None,
        };
        self.whole_number(step).filter(|step| *step > 0.0)
    }

    fn compares_past(&self, test: Node<'v>, holds: bool) -> bool {
        let (Some(left), Some(right), Some(operator)) = (test.node("left"), test.node("right"), test.text("operator"))
        else {
            return false;
        };
        let orders: [&str; 4] = if holds {
            [">", ">=", "!==", "!="]
        } else {
            ["<", "<=", "===", "=="]
        };
        test.is("BinaryExpression")
            && [(left, right, operator.as_ref()), (right, left, mirrored(&operator))]
                .into_iter()
                .any(|(value, limit, order)| {
                    orders.contains(&order)
                        && self.step_from(value).is_some()
                        && self.whole_number(limit).is_some_and(|limit| limit <= MAX_DEPTH)
                })
    }

    /// Whether a test always gives `holds` once the counter is past its limit.
    fn is_settled_past(&self, test: Node<'v>, holds: bool) -> bool {
        let mut claims = vec![(test, holds)];
        while let Some((test, holds)) = claims.pop() {
            if self.compares_past(test, holds) {
                return true;
            }
            let operator = test.text("operator");
            if test.is("UnaryExpression") && operator.as_deref() == Some("!") {
                claims.extend(test.node("argument").map(|argument| (argument, !holds)));
            } else if test.is("LogicalExpression") && operator.as_deref() == Some(if holds { "||" } else { "&&" }) {
                claims.extend(
                    [test.node("left"), test.node("right")]
                        .into_iter()
                        .flatten()
                        .map(|side| (side, holds)),
                );
            }
        }
        false
    }

    fn stops_before(&self, statements: &[Node<'v>], child: Node<'v>) -> bool {
        statements
            .iter()
            .take_while(|statement| **statement != child)
            .any(|statement| {
                statement.is("IfStatement")
                    && leaves(statement.node("consequent"))
                    && statement
                        .node("test")
                        .is_some_and(|test| self.is_settled_past(test, true))
            })
    }

    fn stops_at(&self, parent: Node<'v>, child: Node<'v>) -> bool {
        match parent.kind() {
            "IfStatement" | "ConditionalExpression" => {
                let test = parent.node("test").filter(|test| *test != child);
                test.is_some_and(|test| self.is_settled_past(test, parent.node("alternate") == Some(child)))
            }
            "LogicalExpression" => {
                let operator = parent.text("operator");
                let left = parent
                    .node("left")
                    .filter(|_| parent.node("right") == Some(child) && operator.as_deref() != Some("??"));
                left.is_some_and(|left| self.is_settled_past(left, operator.as_deref() == Some("||")))
            }
            "BlockStatement" => self.stops_before(&parent.nodes("body"), child),
            "SwitchCase" => self.stops_before(&parent.nodes("consequent"), child),
            _ => false,
        }
    }

    /// Whether the call only runs while the counter is below its limit.
    pub fn stops(&self, call: Node<'v>, source: Node<'v>) -> bool {
        let mut child = call;
        for parent in call.ancestors().take_while(|ancestor| *ancestor != source) {
            if self.stops_at(parent, child) {
                return true;
            }
            child = parent;
        }
        false
    }
}
