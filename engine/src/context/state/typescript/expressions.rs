mod writes;

use super::{Lower, ordered, written};
use crate::context::state::facts::{Step, Value};
use crate::typescript::rules::support::view::Node;
use std::borrow::Cow;

pub(super) const MUTATING: &[&str] = &[
    "push",
    "pop",
    "shift",
    "unshift",
    "splice",
    "sort",
    "reverse",
    "fill",
    "add",
    "delete",
    "clear",
    "set",
    "copyWithin",
];
const READING: &[&str] = &[
    "get",
    "has",
    "includes",
    "indexOf",
    "find",
    "findIndex",
    "filter",
    "map",
    "some",
    "every",
    "reduce",
    "slice",
    "join",
    "forEach",
    "entries",
    "keys",
    "values",
    "toString",
    "startsWith",
    "endsWith",
    "trim",
    "at",
    "concat",
];
const ELEMENT: &[&str] = &["get", "find", "at", "values", "entries"];
const HARMLESS: &[&str] = &[
    "includes",
    "indexOf",
    "has",
    "trim",
    "startsWith",
    "endsWith",
    "slice",
    "join",
];

impl Lower<'_> {
    pub(super) fn escapes(&self, node: Node) -> bool {
        let Some(holder) = node.parent() else { return false };
        match holder.kind() {
            "CallExpression" | "NewExpression" => holder.node("callee") != Some(node),
            "ReturnStatement" | "ArrayExpression" | "Property" | "JSXExpressionContainer" | "YieldExpression" => true,
            "VariableDeclarator" => holder.node("init") == Some(node),
            "AssignmentExpression" => holder.node("right") == Some(node),
            "TSAsExpression"
            | "TSNonNullExpression"
            | "ParenthesizedExpression"
            | "ConditionalExpression"
            | "TSSatisfiesExpression"
            | "LogicalExpression" => self.escapes(holder),
            "ArrowFunctionExpression" => holder.node("body") == Some(node),
            "ForOfStatement" | "AssignmentPattern" => holder.node("right") == Some(node),
            "PropertyDefinition" => holder.node("value") == Some(node),
            "MemberExpression" if holder.node("object") == Some(node) => {
                let name = holder
                    .node("property")
                    .and_then(|it| it.text("name"))
                    .unwrap_or_default();
                let called = holder.parent().is_some_and(|call| call.is("CallExpression"));
                let element = |call| ELEMENT.contains(&name.as_ref()) && (self.escapes(call) || written(call));
                let kept = !READING.contains(&name.as_ref()) && !ELEMENT.contains(&name.as_ref());
                holder.parent().filter(|_| called).is_some_and(element)
                    || (called && kept && !MUTATING.contains(&name.as_ref()))
            }
            _ => false,
        }
    }

    fn read(&mut self, node: Node, field: String, out: &mut Vec<Step>) {
        if self.escapes(node) {
            self.shared.insert(field.clone());
        }
        out.push(Step::Read(field));
    }

    fn call(&mut self, node: Node, out: &mut Vec<Step>) {
        let Some(callee) = node.node("callee") else { return };
        let arguments = node.nodes("arguments");
        let set = callee
            .text("name")
            .filter(|name| !self.local(name))
            .and_then(|name| self.setters.get(&*name).cloned());
        if let Some(field) = set {
            self.set_state(node, field, out);
            return;
        }
        self.expression(callee, out);
        for argument in &arguments {
            self.expression(*argument, out);
        }
        let object = callee.node("object");
        let property = callee.node("property").and_then(|it| it.text("name"));
        let property = property.as_deref();
        if object.is_some_and(|it| self.source(it) == "Object") && property == Some("assign") {
            self.reflective |= arguments.first().is_some_and(|it| it.is("ThisExpression"));
        }
        let own = self
            .own_function(callee)
            .map(|name| format!("{name}/{}", arguments.len()));
        let harmless = property.is_some_and(|it| HARMLESS.contains(&it));
        out.push(Step::Call {
            may_throw: own.is_some() || !harmless,
            own,
        });
        let Some((object, (field, other))) = object.and_then(|object| Some((object, self.field_of(object)?))) else {
            return;
        };
        self.accounted.insert(object.index);
        if let Some(by) = property.filter(|it| MUTATING.contains(it)) {
            self.write(node, field, Value::Changed { by: by.to_string() }, other, out);
        }
    }

    /// The function or method of the owner that a call names.
    fn own_function(&self, callee: Node) -> Option<String> {
        let object = callee.node("object").filter(|_| !self.foreign);
        let property = || callee.node("property")?.text("name").map(Cow::into_owned);
        match object.map(|it| it.kind()) {
            Some("Super") => property().map(|name| format!("super.{name}")),
            Some("ThisExpression") => property(),
            _ => callee
                .text("name")
                .map(Cow::into_owned)
                .filter(|name| self.functions.contains(name)),
        }
    }

    fn part(&mut self, node: Node, name: &str, out: &mut Vec<Step>) {
        if let Some(part) = node.node(name) {
            self.expression(part, out);
        }
    }

    fn computed(&mut self, node: Node, name: &str, out: &mut Vec<Step>) {
        if node.flag("computed") {
            self.part(node, name, out);
        }
    }

    fn name(&mut self, node: Node, out: &mut Vec<Step>) {
        let name = node.text("name").unwrap_or_default().into_owned();
        if !self.component || self.local(&name) {
            return;
        }
        if self.fields.contains(&name) {
            self.read(node, name, out);
        } else if let Some(field) = self.setters.get(&name) {
            self.passed.insert(field.clone());
        }
    }

    fn ternary(&mut self, node: Node, out: &mut Vec<Step>) {
        let parts = ["test", "consequent", "alternate"].map(|it| node.node(it));
        let [Some(test), Some(then), Some(otherwise)] = parts else {
            return;
        };
        self.expression(test, out);
        let mut yes = vec![Step::Assume(self.checks(test, true))];
        let mut no = vec![Step::Assume(self.checks(test, false))];
        self.expression(then, &mut yes);
        self.expression(otherwise, &mut no);
        out.push(Step::Branch(yes, no));
    }

    pub(super) fn expression(&mut self, node: Node, out: &mut Vec<Step>) {
        match node.kind() {
            "Identifier" => self.name(node, out),
            "MemberExpression" => match self.field_of(node) {
                Some((field, false)) if !self.component => self.read(node, field, out),
                _ => {
                    self.part(node, "object", out);
                    self.computed(node, "property", out);
                }
            },
            "Property" => {
                self.computed(node, "key", out);
                self.part(node, "value", out);
            }
            "AssignmentExpression" => {
                if let Some(left) = node.node("left") {
                    self.assign(node, left, node.node("right"), out);
                }
            }
            "UpdateExpression" => {
                if let Some(target) = node.node("argument") {
                    self.assign(node, target, None, out);
                }
            }
            "CallExpression" => self.call(node, out),
            "LogicalExpression" => {
                self.part(node, "left", out);
                let mut skipped = Vec::new();
                self.part(node, "right", &mut skipped);
                out.push(Step::Branch(skipped, Vec::new()));
            }
            "NewExpression" => {
                let arguments = node.nodes("arguments");
                let may_throw = !arguments.is_empty();
                for argument in arguments {
                    self.expression(argument, out);
                }
                out.push(Step::Call { own: None, may_throw });
            }
            "AwaitExpression" | "YieldExpression" => {
                self.part(node, "argument", out);
                out.push(Step::Suspend);
            }
            "ArrowFunctionExpression" | "FunctionExpression" => self.later(node, None),
            "ConditionalExpression" => self.ternary(node, out),
            kind if kind.starts_with("TS") => self.part(node, "expression", out),
            "ClassExpression" => {}
            _ => {
                for child in ordered(node) {
                    self.expression(child, out);
                }
            }
        }
    }
}
