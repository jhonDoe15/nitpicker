//! Ported from `keyed/entries/retried-names.mts`: a read that is dropped when its promise turns out to have failed.
use super::super::makers::{own_nodes, static_method};
use super::{is_nothing, value_of};
use crate::typescript::rules::support::nodes::{name_of, unwrap_expression};
use crate::typescript::rules::support::view::Node;

/// The name that holds the promise, and the function that reads it.
struct Retry<'v> {
    name: String,
    function: Node<'v>,
}

impl Retry<'_> {
    fn is_caught(&self, written: Node) -> bool {
        static_method(value_of(written))
            .is_some_and(|(method, receiver)| method == "catch" && name_of(Some(receiver)).as_ref() == Some(&self.name))
    }

    /// `isOutcome`: what is left of the promise after its failure is caught.
    fn is_outcome(&self, node: Node) -> bool {
        if self.is_caught(node) {
            return true;
        }
        let Some(outcome) = name_of(Some(unwrap_expression(node))) else {
            return false;
        };
        let holds_outcome = |each: Node| {
            each.is("VariableDeclarator")
                && name_of(each.node("id")).as_ref() == Some(&outcome)
                && each.node("init").is_some_and(|value| self.is_caught(value))
        };
        let nodes = self.function.node("body").map(own_nodes).unwrap_or_default();
        nodes.into_iter().any(holds_outcome)
    }

    fn asks_for_failure(&self, written: Node) -> bool {
        let test = unwrap_expression(written);
        let operator = test.text("operator");
        let outcome = |key: &str| test.node(key).is_some_and(|side| self.is_outcome(side));
        match (test.kind(), operator.as_deref()) {
            ("UnaryExpression", Some("!")) => outcome("argument"),
            ("BinaryExpression", Some("==" | "===")) => test.node("right").is_some_and(is_nothing) && outcome("left"),
            _ => false,
        }
    }

    fn is_on_failure(&self, written: Node) -> bool {
        let test = unwrap_expression(written);
        if test.is("LogicalExpression") && test.text("operator").as_deref() == Some("||") {
            return ["left", "right"]
                .into_iter()
                .filter_map(|key| test.node(key))
                .any(|side| self.asks_for_failure(side));
        }
        self.asks_for_failure(test)
    }
}

/// `isStraight`: nothing but the `then` side of an `if` and plain blocks lie around the assignment.
fn is_straight(steps: &[Node]) -> bool {
    steps.iter().all(|step| match step.kind() {
        "IfStatement" => step.node("consequent").is_some_and(|taken| steps.contains(&taken)),
        kind => matches!(kind, "BlockStatement" | "ExpressionStatement"),
    })
}

/// `retriedName`: the name an assignment clears only because its promise failed, so the next lines load again.
pub fn retried_name(node: Node, function: Node) -> Option<String> {
    let cleared = node.is("AssignmentExpression") && node.node("right").is_some_and(is_nothing);
    let name = name_of(node.node("left").filter(|_| cleared))?;
    let steps: Vec<Node> = node.ancestors().take_while(|ancestor| *ancestor != function).collect();
    let mut tests = steps
        .iter()
        .filter(|step| step.is("IfStatement"))
        .filter_map(|choice| choice.node("test"));
    let nearest = tests.next()?;
    let only_when_found = tests.all(|test| name_of(Some(unwrap_expression(test))).as_ref() == Some(&name));
    let retry = Retry { name, function };
    (only_when_found && is_straight(&steps) && retry.is_on_failure(nearest)).then_some(retry.name)
}
