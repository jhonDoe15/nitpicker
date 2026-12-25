use super::{Lower, ordered, written};
use crate::context::state::facts::Step;
use crate::context::state::facts::Value;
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
            "ReturnStatement" | "ArrayExpression" | "Property" | "JSXExpressionContainer" => true,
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
            "YieldExpression" => true,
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

    fn write(&mut self, node: Node, field: String, value: Value, other_instance: bool, out: &mut Vec<Step>) {
        self.written.insert(field.clone());
        out.push(Step::Write {
            field,
            line: self.line(node),
            value,
            other_instance,
        });
    }

    fn assign(&mut self, node: Node, target: Node, value: Option<Node>, out: &mut Vec<Step>) {
        if let Some(name) = target
            .text("name")
            .filter(|name| target.is("Identifier") && self.local(name))
        {
            out.push(Step::Forget(name.into_owned()));
        }
        let field = self.field_of(target);
        if field.is_none() {
            if target.flag("computed") && target.node("object").is_some_and(|it| it.is("ThisExpression")) {
                self.reflective = true;
            }
            self.within(node, target, out);
            self.expression(target, out);
        }
        let plain = node.text("operator").is_some_and(|it| it == "=");
        if let Some((field, _)) = field.as_ref().filter(|_| !plain) {
            out.push(Step::Read(field.clone()));
        }
        let operator = node.text("operator").unwrap_or_default();
        let conditional = ["&&=", "||=", "??="].contains(&operator.as_ref());
        let mut taken = Vec::new();
        let steps = if conditional { &mut taken } else { &mut *out };
        value.into_iter().for_each(|value| self.expression(value, steps));
        if let Some((field, other)) = field.filter(|_| !self.component) {
            let value = value.filter(|_| plain).map_or(Value::Opaque, |value| self.value(value));
            self.accounted.insert(target.index);
            self.write(node, field, value, other, steps);
        }
        if conditional {
            out.push(Step::Branch(taken, Vec::new()));
        }
    }

    fn within(&mut self, node: Node, target: Node, out: &mut Vec<Step>) {
        let mut current = target;
        loop {
            let holder = match current.kind() {
                "MemberExpression" => current.node("object"),
                kind if kind.starts_with("TS") || kind == "ParenthesizedExpression" => current.node("expression"),
                _ => None,
            };
            let Some(holder) = holder else { return };
            current = holder;
            if let Some((field, other)) = self.field_of(current) {
                self.accounted.insert(current.index);
                let by = "=".to_string();
                self.write(node, field, Value::Changed { by }, other, out);
                return;
            }
        }
    }

    fn call(&mut self, node: Node, out: &mut Vec<Step>) {
        let Some(callee) = node.node("callee") else { return };
        let arguments = node.nodes("arguments");
        let name = callee.text("name").map(Cow::into_owned);
        if let Some(field) = name
            .as_ref()
            .filter(|it| !self.local(it))
            .and_then(|it| self.setters.get(it))
            .cloned()
        {
            let value = arguments.first().map_or(Value::Null, |first| self.value(*first));
            let updater = arguments
                .first()
                .is_some_and(|it| it.kind().ends_with("FunctionExpression"));
            arguments.iter().for_each(|argument| self.expression(*argument, out));
            let value = if updater { Value::Opaque } else { value };
            self.write(node, field, value, false, out);
            return;
        }
        self.expression(callee, out);
        arguments.iter().for_each(|argument| self.expression(*argument, out));
        let object = callee.node("object");
        let property = callee
            .node("property")
            .and_then(|it| it.text("name"))
            .map(Cow::into_owned);
        let on_this = object.is_some_and(|it| it.is("ThisExpression"));
        if object.is_some_and(|it| self.source(it) == "Object") && property.as_deref() == Some("assign") {
            self.reflective |= arguments.first().is_some_and(|it| it.is("ThisExpression"));
        }
        let arity = arguments.len();
        let own = if object.is_some_and(|it| it.is("Super")) && !self.foreign {
            property.as_ref().map(|it| format!("super.{it}/{arity}"))
        } else if on_this && !self.foreign {
            property.as_ref().map(|it| format!("{it}/{arity}"))
        } else {
            name.filter(|it| self.functions.contains(it))
                .map(|it| format!("{it}/{arity}"))
        };
        let harmless = property.as_deref().is_some_and(|it| HARMLESS.contains(&it));
        out.push(Step::Call {
            may_throw: own.is_some() || !harmless,
            own,
        });
        let mutated = object.and_then(|object| self.field_of(object));
        if let Some(object) = object.filter(|_| mutated.is_some()) {
            self.accounted.insert(object.index);
        }
        let by = property.filter(|it| MUTATING.contains(&it.as_str()));
        if let (Some((field, other)), Some(by)) = (mutated, by) {
            self.write(node, field, Value::Changed { by }, other, out);
        }
    }

    pub(super) fn expression(&mut self, node: Node, out: &mut Vec<Step>) {
        match node.kind() {
            "Identifier" => {
                let name = node.text("name").unwrap_or_default().into_owned();
                if self.component && !self.local(&name) {
                    if self.fields.contains(&name) {
                        self.read(node, name, out);
                    } else if let Some(field) = self.setters.get(&name) {
                        self.passed.insert(field.clone());
                    }
                }
            }
            "MemberExpression" => match self.field_of(node) {
                Some((field, false)) if !self.component => self.read(node, field, out),
                _ => {
                    node.node("object").into_iter().for_each(|it| self.expression(it, out));
                    if node.flag("computed") {
                        node.node("property")
                            .into_iter()
                            .for_each(|it| self.expression(it, out));
                    }
                }
            },
            "Property" => {
                if node.flag("computed") {
                    node.node("key").into_iter().for_each(|it| self.expression(it, out));
                }
                node.node("value").into_iter().for_each(|it| self.expression(it, out));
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
                node.node("left").into_iter().for_each(|it| self.expression(it, out));
                let mut skipped = Vec::new();
                node.node("right")
                    .into_iter()
                    .for_each(|it| self.expression(it, &mut skipped));
                out.push(Step::Branch(skipped, Vec::new()));
            }
            "NewExpression" => {
                node.nodes("arguments")
                    .into_iter()
                    .for_each(|it| self.expression(it, out));
                let may_throw = !node.nodes("arguments").is_empty();
                out.push(Step::Call { own: None, may_throw });
            }
            "AwaitExpression" | "YieldExpression" => {
                node.node("argument")
                    .into_iter()
                    .for_each(|it| self.expression(it, out));
                out.push(Step::Suspend);
            }
            "ArrowFunctionExpression" | "FunctionExpression" => self.later(node, None),
            "ConditionalExpression" => {
                let parts = ["test", "consequent", "alternate"].map(|it| node.node(it));
                if let [Some(test), Some(then), Some(otherwise)] = parts {
                    self.expression(test, out);
                    let mut yes = vec![Step::Assume(self.checks(test, true))];
                    let mut no = vec![Step::Assume(self.checks(test, false))];
                    self.expression(then, &mut yes);
                    self.expression(otherwise, &mut no);
                    out.push(Step::Branch(yes, no));
                }
            }
            kind if kind.starts_with("TS") => {
                node.node("expression")
                    .into_iter()
                    .for_each(|it| self.expression(it, out));
            }
            "ClassExpression" => {}
            _ => ordered(node).into_iter().for_each(|child| self.expression(child, out)),
        }
    }
}
