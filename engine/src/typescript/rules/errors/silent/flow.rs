use super::super::catches::handling::pattern_names;
use super::super::catches::shapes::unwrap;
use super::logs::{CONVERTER, Logs, SHAPE_MEMBERS};
use super::names::{callee_name, last_name, member_name};
use crate::typescript::rules::support::nodes::TYPE_WRAPPERS;
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;
use regex::Regex;
use std::sync::LazyLock;

const COMPARISONS: [&str; 9] = ["===", "!==", "==", "!=", "<", ">", "<=", ">=", "instanceof"];
const CARRIERS: [&str; 8] = [
    "AwaitExpression",
    "SpreadElement",
    "TemplateLiteral",
    "ArrayExpression",
    "ObjectExpression",
    "Property",
    "SequenceExpression",
    "ConditionalExpression",
];
const TEXT_METHODS: [&str; 14] = [
    "toString",
    "toJSON",
    "trim",
    "slice",
    "substring",
    "split",
    "join",
    "replace",
    "replaceAll",
    "concat",
    "toUpperCase",
    "toLowerCase",
    "padEnd",
    "at",
];
static MONITORING: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"^(?:capture|report|record|track|notify|send|emit|publish|dispatch|store|save|persist|enqueue|queue|add|push|set",
        r"|increment|count|metric|audit|alert|handle)|^on[A-Z]",
    ))
    .expect("monitoring")
});

pub struct Flow<'a, 'b, 'l, 's> {
    pub logs: &'l Logs<'a, 'b, 's>,
    pub handler: Node<'s>,
    pub seen: Vec<SymbolId>,
}

impl<'s> Flow<'_, '_, '_, 's> {
    pub fn is_used(&mut self, value: Node<'s>) -> bool {
        let Some(parent) = value.parent().filter(|_| value != self.handler) else {
            return true;
        };
        match parent.kind() {
            "MemberExpression" | "LogicalExpression" => self.is_used(parent),
            kind if TYPE_WRAPPERS.contains(&kind) || CARRIERS.contains(&kind) => self.is_used(parent),
            "UnaryExpression" => {
                let dropped = parent.text("operator").as_deref() == Some("void");
                !dropped
                    && (parent.parent().is_some_and(|outer| outer.is("ExpressionStatement")) || self.is_used(parent))
            }
            "BinaryExpression" => !self.is_shape_or_text(parent) || self.is_used(parent),
            "CallExpression" => self.call_uses(parent, value),
            "NewExpression" => {
                parent.parent().is_some_and(|outer| outer.is("ExpressionStatement")) || self.is_used(parent)
            }
            "IfStatement" => self.branching_uses(parent, value),
            "VariableDeclarator" => {
                let pattern = parent.node("id").filter(|_| parent.node("init") == Some(value));
                pattern.is_some_and(|pattern| self.pattern_used(pattern))
            }
            "AssignmentExpression" => self.assignment_uses(parent, value),
            "ExpressionStatement" => false,
            _ => true,
        }
    }

    fn is_shape_or_text(&self, comparison: Node<'s>) -> bool {
        let operator = comparison.text("operator").unwrap_or_default();
        if !COMPARISONS.contains(&operator.as_ref()) {
            return true;
        }
        let right = comparison.node("right");
        if operator == "instanceof" {
            return right.and_then(last_name).as_deref() == Some("Error");
        }
        let sides = [comparison.node("left"), right];
        sides.into_iter().flatten().map(unwrap).any(|side| {
            let empty = side.is("Literal") && side.get("value") == crate::typescript::rules::support::view::Value::Null;
            let absent = side.is("Identifier") && side.name().as_deref() == Some("undefined");
            empty || absent || (side.is("UnaryExpression") && side.text("operator").as_deref() == Some("typeof"))
        })
    }

    fn call_uses(&mut self, call: Node<'s>, value: Node<'s>) -> bool {
        if call.node("callee") == Some(value) {
            let text = member_name(value).is_some_and(|name| TEXT_METHODS.contains(&name.as_str()));
            return !text || self.is_used(call);
        }
        if self.logs.is_log(call) {
            return false;
        }
        let name = callee_name(call);
        let formats = name.as_deref().is_some_and(|name| !MONITORING.is_match(name)) && self.inside_log(call);
        if formats || name.is_some_and(|name| CONVERTER.is_match(&name)) {
            return self.is_used(call);
        }
        if self.logs.collects_locally(call, self.handler) {
            let collection = call.node("callee").and_then(|callee| callee.node("object"));
            return collection.is_some_and(|collection| self.symbol_used(unwrap(collection)));
        }
        true
    }

    fn inside_log(&self, call: Node<'s>) -> bool {
        let mut node = call;
        while let Some(parent) = node.parent().filter(|_| node != self.handler) {
            let kind = parent.kind();
            if kind == "AwaitExpression" || node.is("AwaitExpression") {
                return false;
            }
            if kind == "CallExpression" {
                if parent.node("callee") != Some(node) && self.logs.is_log(parent) {
                    return true;
                }
            } else if !(CARRIERS.contains(&kind) || TYPE_WRAPPERS.contains(&kind))
                && ![
                    "MemberExpression",
                    "LogicalExpression",
                    "BinaryExpression",
                    "UnaryExpression",
                ]
                .contains(&kind)
            {
                return false;
            }
            node = parent;
        }
        false
    }

    fn branching_uses(&mut self, statement: Node<'s>, test: Node<'s>) -> bool {
        if statement.node("test") != Some(test) {
            return true;
        }
        let flag = |node: Node| {
            node.is("MemberExpression") && member_name(node).is_some_and(|name| !SHAPE_MEMBERS.contains(&name.as_str()))
        };
        let caught = pattern_names(self.handler.node("param"));
        let on_caught = |node: Node| {
            let object = node
                .node("object")
                .map(unwrap)
                .and_then(|object| object.name().map(|name| name.to_string()));
            flag(node) && object.is_some_and(|name| caught.contains(&name))
        };
        let mut tested = unwrap(test);
        while tested.is("UnaryExpression") {
            let Some(inner) = tested.node("argument") else { break };
            tested = unwrap(inner);
        }
        let branches = ["consequent", "alternate"]
            .into_iter()
            .filter_map(|key| statement.node(key));
        flag(tested)
            || test.descendants().into_iter().any(on_caught)
            || !branches
                .into_iter()
                .all(|branch| self.logs.branches_log(branch, self.handler))
    }

    fn assignment_uses(&mut self, assignment: Node<'s>, value: Node<'s>) -> bool {
        if assignment.node("right") != Some(value) {
            return false;
        }
        let Some(target) = assignment.node("left").map(unwrap) else {
            return true;
        };
        !self.logs.declared_within(target, self.handler) || self.symbol_used(target)
    }

    fn pattern_used(&mut self, pattern: Node<'s>) -> bool {
        let identifiers = std::iter::once(pattern)
            .chain(pattern.descendants())
            .filter(|node| node.is("Identifier"));
        identifiers
            .collect::<Vec<_>>()
            .into_iter()
            .any(|identifier| self.logs.declared_within(identifier, self.handler) && self.symbol_used(identifier))
    }

    fn symbol_used(&mut self, identifier: Node<'s>) -> bool {
        let Some(symbol) = self.logs.scopes.variable_named(identifier) else {
            return true;
        };
        if self.seen.contains(&symbol) {
            return false;
        }
        self.seen.push(symbol);
        let reads = self
            .logs
            .scopes
            .references(symbol)
            .into_iter()
            .filter(|reference| reference.read);
        reads.collect::<Vec<_>>().into_iter().any(|reference| {
            let read = reference.identifier;
            let collecting = read
                .parent()
                .filter(|member| member.is("MemberExpression"))
                .and_then(|member| member.parent());
            !collecting.is_some_and(|call| self.logs.collects_locally(call, self.handler)) && self.is_used(read)
        })
    }
}
