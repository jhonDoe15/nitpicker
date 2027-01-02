//! `CrossSiteScripting`: what a request's parameter, query string or header reaches. A parameter handed on as it is
//! read counts as direct (priority 1); trimmed, joined to another text, built into one or kept in a field it is
//! derived (priority 2). The finding's line is where the request was read, and one is given for each pattern,
//! priority, parameter, line and local variable of a method. SpotBugs takes the line of a value read back from a
//! field from the wrong method; the engine gives the line of the read.
mod calls;
mod value;

pub use value::Taint;
use value::{Value, join, joined_text};

use super::run::{Files, Method};
use super::super::Context;
use super::super::idioms::Compiled;
use super::super::taint::lines::after;
use super::sinks::*;
use super::walk::{Domain, State, walk};
use crate::engine::finding::Finding;
use crate::engine::source::named_children;
use crate::java::types::expr::Binding;
use crate::java::types::model::Type;
use std::collections::{HashMap, HashSet};
use tree_sitter::Node;

struct Request<'c, 'a> {
    context: &'c Context<'a>,
    own: &'c str,
    /// The fields a request value is stored into anywhere in the file, by class and name.
    fields: &'c mut Fields,
    files: &'c Files,
    method: Option<Method>,
    /// The pass that only looks for the fields.
    quiet: bool,
    label: String,
    given: HashSet<(&'static str, u8, String, usize, Option<String>)>,
    /// `setContentType("text/plain")` came earlier in the method: its servlet writer is not reported.
    plain: bool,
}

pub type Fields = HashMap<(String, String), Taint>;

pub fn check<'a>(context: &Context<'a>, own: &str, methods: &[Compiled<'a>], seen: (&mut Fields, &Files), quiet: bool) {
    let mut request = Request {
        context,
        own,
        fields: seen.0,
        files: seen.1,
        method: None,
        quiet,
        label: String::new(),
        given: HashSet::new(),
        plain: false,
    };
    for method in methods {
        request.label.clone_from(&method.label);
        request.given.clear();
        request.plain = false;
        if let Some(body) = super::body(method) {
            let parameters = super::parameters(context, method.member);
            request.method = super::method(context, own, method.member, parameters.len());
            let state = parameters
                .into_iter()
                .enumerate()
                .map(|(at, name)| (name, Value::Parameter(at)))
                .collect();
            walk(&mut request, body, state);
        }
    }
}

impl<'a> Request<'_, 'a> {
    fn report(&mut self, pattern: &'static str, at: Node<'a>, argument: Node<'a>, taint: &Taint) {
        let priority = match pattern {
            ABSOLUTE | RELATIVE => 2,
            _ if taint.direct => 1,
            _ => 2,
        };
        let local = (argument.kind() == "identifier").then(|| self.context.text(argument).to_string());
        let path = matches!(pattern, ABSOLUTE | RELATIVE);
        let source = if path { taint.source } else { 0 };
        let key = (pattern, priority, taint.name.clone(), source, local);
        // A derived value after a direct one of the same parameter and local is not reported again.
        let repeated = !path && priority == 2 && self.given.contains(&(key.0, 1, key.2.clone(), 0, key.4.clone()));
        if repeated || !self.given.insert(key) {
            return;
        }
        if let Some(found) = self.finding(pattern, at, taint.line, priority) {
            self.context.push(found);
        }
    }

    fn finding(&self, pattern: &'static str, at: Node<'a>, line: usize, priority: u8) -> Option<Finding> {
        if self.quiet || !self.context.wants(&[pattern]) {
            return None;
        }
        let message = format!("{} in {}", message(pattern), self.label);
        let place = super::super::place::function(&self.label);
        let found = self
            .context
            .finding_listed(pattern, at, line, message, place, Vec::new());
        found.map(|finding| Finding {
            priority: Some(priority),
            ..finding
        })
    }

    fn sink(&mut self, pattern: &'static str, at: Node<'a>, argument: Option<&(Node<'a>, Value)>) {
        if let Some((node, value)) = argument
            && let Some(taint) = value.handed()
            && !(self.plain && pattern == SERVLET)
        {
            self.report(pattern, at, *node, &taint);
        }
    }

    fn file(&mut self, at: Node<'a>, argument: Option<&(Node<'a>, Value)>) {
        if let Some((_, Value::Parameter(parameter))) = argument
            && let Some(method) = self.method.clone()
            && !self.quiet
        {
            self.files.sink((method, *parameter));
        }
        if let Some((_, value)) = argument
            && let Some(taint) = value.taint()
        {
            let pattern = if taint.direct { ABSOLUTE } else { RELATIVE };
            self.sink(pattern, at, argument);
        }
    }

    fn field(&self, name: &(String, String), at: Node<'a>) -> Value {
        match self.fields.get(name) {
            Some(taint) => Value::Tainted(Taint {
                line: after(self.context, at),
                direct: false,
                source: taint.source,
                name: taint.name.clone(),
            }),
            None => Value::Clean,
        }
    }

    /// The field a name or `this.name` stands for.
    fn field_name(&self, node: Node<'a>) -> Option<(String, String)> {
        let context = self.context;
        match node.kind() {
            "identifier" => match context.resolver.binding(node, context.text(node)) {
                Some(Binding::Field(_, class, _)) => Some((class.name.clone(), context.text(node).to_string())),
                _ => None,
            },
            "field_access" => {
                let object = node.child_by_field_name("object")?;
                let class = match object.kind() {
                    "this" => Some(self.own.to_string()),
                    _ => context.resolver.class_name(node, context.text(object)),
                };
                let field = node.child_by_field_name("field")?;
                Some((class?, context.text(field).to_string()))
            }
            _ => None,
        }
    }

    fn arguments(&mut self, node: Node<'a>, state: &mut State<Value>) -> Vec<(Node<'a>, Value)> {
        let written = node
            .child_by_field_name("arguments")
            .map_or_else(Vec::new, named_children);
        written
            .into_iter()
            .filter(|argument| !argument.kind().ends_with("comment"))
            .map(|argument| (argument, self.value(argument, state)))
            .collect()
    }

    fn class_of(&self, node: Node<'a>) -> Option<String> {
        match self.context.resolver.type_of(node)?.erased() {
            Type::Class(class, _) => Some(class),
            _ => None,
        }
    }

}

impl<'a> Domain<'a> for Request<'_, 'a> {
    type Value = Value;

    fn value(&mut self, node: Node<'a>, state: &mut State<Value>) -> Value {
        let context = self.context;
        match node.kind() {
            "identifier" => match state.get(context.text(node)) {
                Some(held) => held.clone(),
                None => self
                    .field_name(node)
                    .map_or(Value::Clean, |name| self.field(&name, node)),
            },
            "field_access" => {
                if let Some(object) = node.child_by_field_name("object") {
                    self.value(object, state);
                }
                self.field_name(node)
                    .map_or(Value::Clean, |name| self.field(&name, node))
            }
            "string_literal" if context.text(node) == "\"\"" => Value::Empty,
            "parenthesized_expression" => node
                .named_child(0)
                .map_or(Value::Clean, |inner| self.value(inner, state)),
            "cast_expression" => node
                .child_by_field_name("value")
                .map_or(Value::Clean, |inner| self.value(inner, state)),
            "method_invocation" => self.called(node, state),
            "explicit_constructor_invocation" => self.chained(node, state),
            "object_creation_expression" => self.created(node, state),
            "assignment_expression" => self.assigned(node, state),
            "binary_expression" => {
                let parts = ["left", "right"].map(|side| {
                    node.child_by_field_name(side)
                        .map_or(Value::Clean, |part| self.value(part, state))
                });
                let text = self.class_of(node).is_some_and(|class| class == "java.lang.String");
                match text {
                    true => joined_text(&parts[0], &parts[1]),
                    false => Value::Clean,
                }
            }
            "ternary_expression" => {
                if let Some(condition) = node.child_by_field_name("condition") {
                    self.value(condition, state);
                }
                let mut other = state.clone();
                let left = node
                    .child_by_field_name("consequence")
                    .map_or(Value::Clean, |part| self.value(part, state));
                let right = node
                    .child_by_field_name("alternative")
                    .map_or(Value::Clean, |part| self.value(part, &mut other));
                self.join(&left, &right)
            }
            "switch_expression" => {
                if let Some(after) = walk(self, node, state.clone()) {
                    *state = after;
                }
                Value::Clean
            }
            "lambda_expression" | "class_body" => Value::Clean,
            _ => {
                for part in named_children(node) {
                    self.value(part, state);
                }
                Value::Clean
            }
        }
    }

    fn join(&self, left: &Value, right: &Value) -> Value {
        join(left, right)
    }

    fn declare(&mut self, name: Node<'a>, value: Option<Value>, state: &mut State<Value>) {
        state.insert(self.context.text(name).to_string(), value.unwrap_or(Value::Clean));
    }
}
