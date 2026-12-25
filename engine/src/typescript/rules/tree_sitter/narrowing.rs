//! `field-narrowing`: the node types a lookup's receiver is narrowed to by an enclosing `if`, `&&`, conditional,
//! `switch` case or early exit that compares its `type`, unless the receiver is assigned in between.
use crate::typescript::rules::patterns::syntax::operands_of;
use crate::typescript::rules::signatures::name_of;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::{Node, Value};

const EXIT_STATEMENTS: [&str; 4] = [
    "ReturnStatement",
    "ThrowStatement",
    "ContinueStatement",
    "BreakStatement",
];
const TYPE_PROPERTIES: [&str; 2] = ["type", "nodeType"];

/// `literalText`: a string literal or a template without placeholders.
pub fn literal_text(node: Option<Node>) -> Option<String> {
    let node = node?;
    if node.is("TemplateLiteral") {
        if !node.nodes("expressions").is_empty() {
            return None;
        }
        let quasi = node.nodes("quasis").into_iter().next()?;
        return match quasi.get("value") {
            Value::Node(index) => quasi.view.at(index).text("cooked").map(|cooked| cooked.into_owned()),
            _ => None,
        };
    }
    let text = node.is("Literal") && matches!(node.get("value"), Value::Text(..));
    if text {
        node.text("value").map(|value| value.into_owned())
    } else {
        None
    }
}

struct Receiver<'t> {
    text: &'t str,
    source: &'t str,
}

impl Receiver<'_> {
    fn of(&self, node: Node) -> &str {
        &self.source[node.start() as usize..node.end() as usize]
    }

    fn is_type_of(&self, node: Node) -> bool {
        node.is("MemberExpression")
            && !node.flag("computed")
            && name_of(node.node("property")).is_some_and(|name| TYPE_PROPERTIES.contains(&name.as_str()))
            && node.node("object").is_some_and(|object| self.of(object) == self.text)
    }

    fn compared_type(&self, operand: Node, operator: &str) -> Option<String> {
        if !operand.is("BinaryExpression") || operand.text("operator").as_deref() != Some(operator) {
            return None;
        }
        let (left, right) = (operand.node("left")?, operand.node("right")?);
        let (member, other) = if self.is_type_of(left) {
            (left, right)
        } else {
            (right, left)
        };
        if self.is_type_of(member) {
            literal_text(Some(other))
        } else {
            None
        }
    }

    fn type_in_test(&self, test: Node, joiner: &str, operator: &str) -> Option<String> {
        operands_of(test, joiner)
            .into_iter()
            .find_map(|operand| self.compared_type(operand, operator))
    }
}

fn exits(statement: Node) -> bool {
    let mut last = statement;
    while last.is("BlockStatement")
        && let Some(inner) = last.nodes("body").last().copied()
    {
        last = inner;
    }
    EXIT_STATEMENTS.contains(&last.kind())
}

fn exit_guard(statement: Node, receiver: &Receiver) -> Option<(String, u32)> {
    if !statement.is("IfStatement")
        || statement.get("alternate") != Value::Null
        || !statement.node("consequent").is_some_and(exits)
    {
        return None;
    }
    receiver
        .type_in_test(statement.node("test")?, "||", "!==")
        .map(|kind| (kind, statement.end()))
}

fn early_exit_type(block: Node, child: Node, receiver: &Receiver) -> Option<(String, u32)> {
    for statement in block.nodes("body") {
        if statement.start() >= child.start() {
            return None;
        }
        if let Some(guard) = exit_guard(statement, receiver) {
            return Some(guard);
        }
    }
    None
}

fn switch_types(switch_case: Node, receiver: &Receiver) -> Vec<String> {
    let Some(switch) = switch_case.parent() else {
        return Vec::new();
    };
    if !switch
        .node("discriminant")
        .is_some_and(|discriminant| receiver.is_type_of(discriminant))
    {
        return Vec::new();
    }
    let cases = switch.nodes("cases");
    let Some(index) = cases.iter().position(|case| *case == switch_case) else {
        return Vec::new();
    };
    let mut types = Vec::new();
    for (offset, current) in cases[..=index].iter().rev().enumerate() {
        let text = literal_text(current.node("test"));
        match text {
            Some(text) if offset == 0 || current.nodes("consequent").is_empty() => types.push(text),
            _ => return if offset == 0 { Vec::new() } else { types },
        }
    }
    types
}

fn guarding_test<'v>(parent: Node<'v>, child: Node<'v>) -> Option<Node<'v>> {
    if (parent.is("IfStatement") || parent.is("ConditionalExpression")) && parent.node("consequent") == Some(child) {
        return parent.node("test");
    }
    let and = parent.is("LogicalExpression")
        && parent.text("operator").as_deref() == Some("&&")
        && parent.node("right") == Some(child);
    if and { parent.node("left") } else { None }
}

fn narrowing_at(parent: Node, child: Node, receiver: &Receiver) -> Option<(Vec<String>, u32)> {
    if parent.is("SwitchCase") {
        let in_body = parent.nodes("consequent").contains(&child);
        let types = if in_body {
            switch_types(parent, receiver)
        } else {
            Vec::new()
        };
        return (!types.is_empty()).then(|| (types, parent.start()));
    }
    if parent.is("BlockStatement") {
        return early_exit_type(parent, child, receiver).map(|(kind, end)| (vec![kind], end));
    }
    let test = guarding_test(parent, child)?;
    receiver
        .type_in_test(test, "&&", "===")
        .map(|kind| (vec![kind], child.start()))
}

/// `assignedBetween`: a write to the root variable of the receiver inside the range.
fn assigned_between(scopes: &Scopes, receiver: Node, at: Node, (from, to): (u32, u32)) -> bool {
    let mut root = receiver;
    while root.is("MemberExpression")
        && let Some(object) = root.node("object")
    {
        root = object;
    }
    if !root.is("Identifier") {
        return false;
    }
    let Some(symbol) = root.name().and_then(|name| scopes.variable_by_name(&name, at.start())) else {
        return false;
    };
    scopes
        .references(symbol)
        .iter()
        .any(|reference| reference.write && reference.identifier.start() >= from && reference.identifier.end() <= to)
}

/// `narrowedTypes`: the types the closest narrowing gives the receiver at the lookup, if any.
pub fn narrowed_types(scopes: &Scopes, source: &str, node: Node, receiver_node: Node) -> Vec<String> {
    let receiver = Receiver {
        text: &source[receiver_node.start() as usize..receiver_node.end() as usize],
        source,
    };
    let mut child = node;
    for parent in node.ancestors() {
        if !parent.is("Program")
            && let Some((types, start)) = narrowing_at(parent, child, &receiver)
            && !assigned_between(scopes, receiver_node, node, (start, node.start()))
        {
            return types;
        }
        child = parent;
    }
    Vec::new()
}
