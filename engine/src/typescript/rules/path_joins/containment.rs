//! `path-containment.mts`: a sink argument guarded by a containment check on the same variable: inside an
//! `if (full.startsWith(base + sep))`, or after an `if` that leaves when `path.relative(...)` starts with `..` (or
//! equals `..` or starts with `..` and a separator).
mod bases;

use super::Scope;
use super::guard_calls::calls_throwing_guard;
use super::listed::unwrap_of;
use super::quasi_cooked;
use crate::typescript::rules::security_values::{resolve_constant, string_value, variable_of};
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::rules::test_assertions::unowned_async::nodes::imported_callee_name;
use oxc_semantic::SymbolId;

pub const CONTAINMENT_WRAPPERS: [&str; 4] = [
    "TSAsExpression",
    "TSNonNullExpression",
    "TSSatisfiesExpression",
    "ChainExpression",
];
pub const EXITS: [&str; 4] = [
    "ReturnStatement",
    "ThrowStatement",
    "ContinueStatement",
    "BreakStatement",
];
const FUNCTIONS: [&str; 3] = ["ArrowFunctionExpression", "FunctionExpression", "FunctionDeclaration"];
const MAX_PIECES: usize = 10_000;

#[derive(Clone, Copy, PartialEq)]
pub enum Containment {
    Inside,
    Outside,
}

fn matches_every_dot(method: &str, search: Node) -> bool {
    if !search.is("Literal") {
        return false;
    }
    if let Value::Node(at) = search.get("regex") {
        let regex = search.view.at(at);
        let global = regex
            .text("flags")
            .is_some_and(|flags| flags.contains('g') && !flags.contains('y'));
        return regex.text("pattern").as_deref() == Some(r"\.") && global;
    }
    method == "replaceAll" && string_value(Some(search)).is_some_and(|text| text == ".")
}

/// `removesEveryDot`: `replaceAll('.', ...)` or a global `/\./` replacement by constant text without a dot or `$`.
pub fn removes_every_dot(node: Node) -> bool {
    let Some(callee) = node
        .node("callee")
        .filter(|callee| node.is("CallExpression") && callee.is("MemberExpression") && !callee.flag("computed"))
    else {
        return false;
    };
    let method = callee
        .node("property")
        .and_then(|property| property.name())
        .map(|name| name.into_owned())
        .unwrap_or_default();
    let arguments = node.nodes("arguments");
    let (Some(search), Some(replacement)) = (arguments.first(), arguments.get(1)) else {
        return false;
    };
    matches!(method.as_str(), "replace" | "replaceAll")
        && matches_every_dot(&method, *search)
        && string_value(Some(*replacement)).is_some_and(|text| !text.contains(['.', '$']))
}

fn literal_texts(node: Node) -> Vec<String> {
    if node.is("TemplateLiteral") {
        return node
            .nodes("quasis")
            .into_iter()
            .filter_map(|quasi| cooked(quasi))
            .collect();
    }
    if !(node.is("BinaryExpression") && node.text("operator").as_deref() == Some("+")) {
        return Vec::new();
    }
    let mut texts = Vec::new();
    let mut pending = vec![node];
    while let Some(current) = pending.pop() {
        if current.is("BinaryExpression") && current.text("operator").as_deref() == Some("+") {
            pending.extend(current.node("right"));
            pending.extend(current.node("left"));
        } else {
            texts.extend(string_value(Some(current)));
        }
    }
    texts
}

fn cooked(quasi: Node) -> Option<String> {
    match quasi.get("value") {
        Value::Node(index) => quasi.view.at(index).text("cooked").map(|text| text.into_owned()),
        _ => None,
    }
}

/// `dotsSurround`: one literal ends with a dot and a later one starts with a dot, so an empty value forms `..`.
pub fn dots_surround(node: Node) -> bool {
    let texts = literal_texts(node);
    texts
        .iter()
        .position(|text| text.ends_with('.'))
        .is_some_and(|first| texts[first + 1..].iter().any(|text| text.starts_with('.')))
}

pub struct Check<'c, 'a, 'b, 's> {
    pub scope: &'c Scope<'a, 'b, 's>,
    pub variable: SymbolId,
}

fn wrapped(node: Node) -> Node {
    unwrap_of(node, &CONTAINMENT_WRAPPERS)
}

fn last_quasi_cooked(template: Node) -> Option<String> {
    quasi_cooked(template, template.nodes("quasis").len().checked_sub(1)?)
}

impl<'s> Check<'_, '_, '_, 's> {
    fn callee_name(&self, call: Node) -> Option<String> {
        call.node("callee")
            .and_then(|callee| imported_callee_name(callee, &self.scope.path_module))
    }

    fn last_piece(&self, node: Node<'s>) -> Option<Node<'s>> {
        let resolved = resolve_constant(self.scope.scopes, Some(node))?;
        if resolved.is("BinaryExpression") && resolved.text("operator").as_deref() == Some("+") {
            return resolved.node("right");
        }
        let ends_with_expression = resolved.is("TemplateLiteral") && last_quasi_cooked(resolved).as_deref() == Some("");
        if ends_with_expression {
            resolved.nodes("expressions").into_iter().last()
        } else {
            None
        }
    }

    fn ends_with_separator(&self, node: Node<'s>) -> bool {
        let mut last = node;
        for _ in 0..MAX_PIECES {
            match self.last_piece(last) {
                Some(next) => last = next,
                None => break,
            }
        }
        let Some(last) = resolve_constant(self.scope.scopes, Some(last)) else {
            return false;
        };
        let text = if last.is("TemplateLiteral") {
            last_quasi_cooked(last)
        } else {
            string_value(Some(last))
        };
        imported_callee_name(last, &self.scope.path_module).as_deref() == Some("sep")
            || text.is_some_and(|text| text.ends_with(['\\', '/']))
    }

    pub fn is_path_of(&self, node: Node<'s>) -> bool {
        let expression = wrapped(node);
        let arguments = expression.list("arguments");
        let normalized = expression.is("CallExpression")
            && arguments.len() == 1
            && matches!(self.callee_name(expression).as_deref(), Some("resolve" | "normalize"));
        let target = if normalized {
            arguments[0].map(wrapped)
        } else {
            Some(expression)
        };
        target.is_some_and(|target| {
            target.is("Identifier") && variable_of(self.scope.scopes, target) == Some(self.variable)
        })
    }

    fn is_relative_of(&self, node: Node<'s>) -> bool {
        let Some(call) = resolve_constant(self.scope.scopes, Some(wrapped(node))).map(wrapped) else {
            return false;
        };
        let second = call.list("arguments").get(1).copied().flatten();
        call.is("CallExpression")
            && self.callee_name(call).as_deref() == Some("relative")
            && second.is_some_and(|second| self.is_path_of(second))
    }

    fn direct_containment(&self, node: Node<'s>) -> Option<Containment> {
        let call = wrapped(node);
        let callee = call
            .node("callee")
            .filter(|callee| call.is("CallExpression") && callee.is("MemberExpression") && !callee.flag("computed"))?;
        if callee.node("property").and_then(|property| property.name()).as_deref() != Some("startsWith") {
            return None;
        }
        let prefix = call.list("arguments").first().copied().flatten()?;
        let receiver = callee.node("object")?;
        if self.is_path_of(receiver) && self.ends_with_separator(prefix) {
            return Some(Containment::Inside);
        }
        let escapes = string_value(resolve_constant(self.scope.scopes, Some(prefix))).as_deref() == Some("..");
        (escapes && self.is_relative_of(receiver)).then_some(Containment::Outside)
    }

    fn is_separator(&self, node: Node<'s>) -> bool {
        imported_callee_name(node, &self.scope.path_module).as_deref() == Some("sep")
    }

    fn is_parent_text(&self, node: Node<'s>) -> bool {
        string_value(resolve_constant(self.scope.scopes, Some(node))).as_deref() == Some("..")
    }

    fn is_parent_prefix(&self, node: Node<'s>) -> bool {
        let Some(prefix) = resolve_constant(self.scope.scopes, Some(node)) else {
            return false;
        };
        if prefix.is("TemplateLiteral") {
            let expressions = prefix.nodes("expressions");
            let quasis: Vec<Option<String>> = (0..prefix.nodes("quasis").len())
                .map(|index| quasi_cooked(prefix, index))
                .collect();
            let around = quasis.len() == 2 && quasis[0].as_deref() == Some("..") && quasis[1].as_deref() == Some("");
            return around && expressions.len() == 1 && self.is_separator(expressions[0]);
        }
        if prefix.is("BinaryExpression") && prefix.text("operator").as_deref() == Some("+") {
            let parent = string_value(prefix.node("left")).as_deref() == Some("..");
            return parent && prefix.node("right").is_some_and(|right| self.is_separator(right));
        }
        false
    }

    fn is_separator_escape(&self, node: Node<'s>, wanted: Containment) -> bool {
        let mut test = wrapped(node);
        if wanted == Containment::Inside {
            let negated = test.is("UnaryExpression") && test.text("operator").as_deref() == Some("!");
            let Some(argument) = test.node("argument").filter(|_| negated) else {
                return false;
            };
            test = wrapped(argument);
        }
        let callee = test
            .node("callee")
            .filter(|callee| test.is("CallExpression") && callee.is("MemberExpression") && !callee.flag("computed"));
        let starts = callee.filter(|callee| {
            callee.node("property").and_then(|property| property.name()).as_deref() == Some("startsWith")
        });
        let receiver = starts.and_then(|callee| callee.node("object"));
        let prefix = test.list("arguments").first().copied().flatten();
        receiver.is_some_and(|receiver| self.is_relative_of(receiver))
            && prefix.is_some_and(|prefix| self.is_parent_prefix(prefix))
    }

    fn is_parent_equality(&self, node: Node<'s>, wanted: Containment) -> bool {
        let test = wrapped(node);
        let operators = if wanted == Containment::Outside {
            ["===", "=="]
        } else {
            ["!==", "!="]
        };
        if !test.is("BinaryExpression")
            || !test
                .text("operator")
                .is_some_and(|operator| operators.contains(&operator.as_ref()))
        {
            return false;
        }
        let (Some(left), Some(right)) = (test.node("left"), test.node("right")) else {
            return false;
        };
        [(left, right), (right, left)]
            .into_iter()
            .any(|(relative, parent)| self.is_parent_text(parent) && self.is_relative_of(relative))
    }

    /// `checkOperands`: the operands of the chain that can prove `wanted`, each with whether it is such a check.
    pub fn check_operands(&self, test: Node<'s>, wanted: Containment) -> Vec<(Node<'s>, bool)> {
        let checks = |node: Node<'s>| {
            self.containment(node) == Some(wanted)
                || self.is_separator_escape(node, wanted)
                || self.is_parent_equality(node, wanted)
        };
        logical_operands(test, operator_of(wanted))
            .into_iter()
            .map(|node| (node, checks(node)))
            .collect()
    }

    pub fn proves(&self, test: Node<'s>, wanted: Containment) -> bool {
        let operands = logical_operands(test, operator_of(wanted));
        operands
            .iter()
            .any(|operand| self.containment(*operand) == Some(wanted))
            || (operands
                .iter()
                .any(|operand| self.is_separator_escape(*operand, wanted))
                && operands.iter().any(|operand| self.is_parent_equality(*operand, wanted)))
    }

    pub fn leaves_when_outside(&self, statement: Node<'s>, exits: &[&str]) -> bool {
        let Some(consequent) = statement.node("consequent").filter(|_| statement.is("IfStatement")) else {
            return false;
        };
        let last = if consequent.is("BlockStatement") {
            consequent.nodes("body").into_iter().last()
        } else {
            Some(consequent)
        };
        last.is_some_and(|last| exits.contains(&last.kind()))
            && statement
                .node("test")
                .is_some_and(|test| self.proves(test, Containment::Outside))
    }

    fn checks_before(&self, statements: &[Node<'s>], child: Node<'s>) -> bool {
        let earlier = statements.iter().position(|statement| *statement == child).unwrap_or(0);
        statements[..earlier]
            .iter()
            .any(|statement| self.leaves_when_outside(*statement, &EXITS) || calls_throwing_guard(self, *statement))
    }

    fn guards(&self, node: Node<'s>, child: Node<'s>) -> bool {
        if node.is("IfStatement") && node.node("consequent") == Some(child) {
            return node
                .node("test")
                .is_some_and(|test| self.proves(test, Containment::Inside));
        }
        let key = if node.is("SwitchCase") { "consequent" } else { "body" };
        if !matches!(node.get(key), Value::List(..)) {
            return false;
        }
        let items = node.list(key);
        if items.iter().any(Option::is_none) {
            return false;
        }
        let statements: Vec<Node> = items.into_iter().flatten().collect();
        self.checks_before(&statements, child)
    }
}

fn operator_of(wanted: Containment) -> &'static str {
    if wanted == Containment::Outside { "||" } else { "&&" }
}

fn joins(node: Node, operator: &str) -> bool {
    node.is("LogicalExpression") && node.text("operator").as_deref() == Some(operator)
}

/// `logicalOperands`: the operands of a chain of one logical operator, left to right.
fn logical_operands<'v>(test: Node<'v>, operator: &str) -> Vec<Node<'v>> {
    let mut found = Vec::new();
    let mut pending = vec![test];
    while let Some(node) = pending.pop() {
        if joins(node, operator) {
            pending.extend(node.node("right"));
            pending.extend(node.node("left"));
        } else {
            found.push(node);
        }
    }
    found
}

/// `isContained`: a guard on the variable the argument names, between the sink and its function.
pub fn is_contained<'s>(scope: &Scope<'_, '_, 's>, sink: Node<'s>, argument: Node<'s>) -> bool {
    let target = wrapped(argument);
    let variable = if target.is("Identifier") {
        variable_of(scope.scopes, target)
    } else {
        None
    };
    let Some(variable) = variable else { return false };
    let check = Check { scope, variable };
    let mut child = sink;
    if FUNCTIONS.contains(&sink.kind()) {
        return false;
    }
    for node in sink.ancestors() {
        if check.guards(node, child) {
            return true;
        }
        if FUNCTIONS.contains(&node.kind()) {
            return false;
        }
        child = node;
    }
    false
}
