//! `CrossSiteScripting`: what a request's parameter, query string or header reaches. A parameter handed on as it is
//! read counts as direct (priority 1); trimmed, joined to another text, built into one or kept in a field it is
//! derived (priority 2). The finding's line is where the request was read, and one is given for each pattern,
//! priority, parameter, line and local variable of a method. SpotBugs takes the line of a value read back from a
//! field from the wrong method; the engine gives the line of the read.
use super::super::Context;
use super::super::idioms::Compiled;
use super::super::idioms::encoding::written_owner;
use super::super::taint::lines::{after, line};
use super::sinks::*;
use super::walk::{Domain, State, walk};
use crate::engine::source::named_children;
use crate::java::types::expr::Binding;
use crate::java::types::model::Type;
use std::collections::{HashMap, HashSet};
use tree_sitter::Node;

#[derive(Clone)]
pub struct Taint {
    direct: bool,
    line: usize,
    /// The call the value was read by.
    source: usize,
    /// The name of the parameter or header as written.
    name: String,
}

#[derive(Clone)]
pub enum Value {
    Clean,
    Empty,
    Tainted(Taint),
    /// The writer of a servlet response, or its output stream.
    Writer,
    Stream,
    Builder(Option<Taint>),
}

impl Value {
    fn taint(&self) -> Option<&Taint> {
        match self {
            Value::Tainted(taint) => Some(taint),
            _ => None,
        }
    }

    /// What a sink is handed: a builder prints the request value it holds.
    fn handed(&self) -> Option<Taint> {
        match self {
            Value::Tainted(taint) => Some(taint.clone()),
            Value::Builder(held) => held.clone().map(|taint| Taint {
                direct: false,
                ..taint
            }),
            _ => None,
        }
    }
}

fn derived(taint: &Taint) -> Value {
    Value::Tainted(Taint {
        direct: false,
        ..taint.clone()
    })
}

struct Request<'c, 'a> {
    context: &'c Context<'a>,
    own: &'c str,
    /// The fields of the class a request value was stored into, in the order of the code.
    fields: HashMap<String, Taint>,
    label: String,
    given: HashSet<(&'static str, u8, String, usize, Option<String>)>,
    /// `setContentType("text/plain")` came earlier in the method: its servlet writer is not reported.
    plain: bool,
}

pub fn check<'a>(context: &Context<'a>, own: &str, methods: &[Compiled<'a>]) {
    let mut request = Request {
        context,
        own,
        fields: HashMap::new(),
        label: String::new(),
        given: HashSet::new(),
        plain: false,
    };
    for method in methods {
        request.label.clone_from(&method.label);
        request.given.clear();
        request.plain = false;
        if let Some(body) = super::body(method) {
            walk(&mut request, body, State::new());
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
        if !self.given.insert(key) || !self.context.wants(&[pattern]) {
            return;
        }
        let message = format!("{} in {}", message(pattern), self.label);
        let place = super::super::place::function(&self.label);
        self.context
            .report_listed(pattern, at, taint.line, message, place, priority, Vec::new());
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
        if let Some((_, value)) = argument
            && let Some(taint) = value.taint()
        {
            let pattern = if taint.direct { ABSOLUTE } else { RELATIVE };
            self.sink(pattern, at, argument);
        }
    }

    fn field(&self, name: &str, at: Node<'a>) -> Value {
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
    fn field_name(&self, node: Node<'a>) -> Option<&'a str> {
        let context = self.context;
        match node.kind() {
            "identifier" => matches!(
                context.resolver.binding(node, context.text(node)),
                Some(Binding::Field(..))
            )
            .then(|| &context.file.text[node.byte_range()]),
            "field_access" => node
                .child_by_field_name("field")
                .map(|field| &context.file.text[field.byte_range()]),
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

    fn called(&mut self, node: Node<'a>, state: &mut State<Value>) -> Value {
        let context = self.context;
        let object = node.child_by_field_name("object");
        let receiver = object.map_or(Value::Clean, |object| self.value(object, state));
        let arguments = self.arguments(node, state);
        let Some(name) = node.child_by_field_name("name").map(|name| context.text(name)) else {
            return Value::Clean;
        };
        let written = object.map(|object| context.text(object));
        if matches!(name, "get" | "of")
            && written
                .and_then(|written| context.resolver.class_name(node, written))
                .is_some_and(|class| matches!(class.as_str(), "java.nio.file.Paths" | "java.nio.file.Path"))
        {
            self.file(node, arguments.first());
            return Value::Clean;
        }
        match (&receiver, name) {
            (Value::Tainted(taint), "trim") => return derived(taint),
            (Value::Builder(held), "append") => {
                let added = arguments.first().and_then(|(_, value)| match value {
                    Value::Builder(inner) => inner.clone(),
                    value => value.taint().cloned(),
                });
                let built = Value::Builder(held.clone().or(added));
                self.rebuild(object, &built, state);
                return built;
            }
            (Value::Builder(held), "toString") => return held.as_ref().map_or(Value::Clean, derived),
            (Value::Writer, "print" | "println" | "write") if arguments.len() == 1 => {
                self.sink(SERVLET, node, arguments.first());
                return Value::Clean;
            }
            _ => {}
        }
        let Some(owner) = written_owner(context, self.own, node) else {
            return Value::Clean;
        };
        let literal = |argument: Option<&(Node, Value)>| {
            argument.map_or_else(String::new, |(node, _)| context.text(*node).to_string())
        };
        let read = |direct| {
            Value::Tainted(Taint {
                direct,
                line: line(context, node),
                source: node.id(),
                name: literal(arguments.first()),
            })
        };
        if servlet(&owner, "http.HttpServletRequest") {
            return match name {
                "getParameter" => read(true),
                "getQueryString" | "getHeader" => read(false),
                _ => Value::Clean,
            };
        }
        if servlet(&owner, "http.HttpServletResponse") {
            match name {
                "getWriter" => return Value::Writer,
                "setContentType" => {
                    self.plain |= arguments.first().is_some_and(|(node, _)| context.text(*node) == "\"text/plain\"");
                }
                "getOutputStream" => return Value::Stream,
                "setHeader" | "addHeader" => self.sink(HEADER, node, arguments.get(1)),
                "sendRedirect" => self.sink(HEADER, node, arguments.first()),
                "sendError" => self.sink(ERROR, node, arguments.get(1)),
                _ => {}
            }
        }
        if servlet(&owner, "jsp.JspWriter") && matches!(name, "print" | "println" | "write") && arguments.len() == 1 {
            self.sink(JSP, node, arguments.first());
        }
        Value::Clean
    }

    /// What a chain of `append` calls on a local builder leaves in the local.
    fn rebuild(&self, object: Option<Node<'a>>, built: &Value, state: &mut State<Value>) {
        let mut root = object;
        while let Some(node) = root.filter(|node| node.kind() == "method_invocation") {
            root = node.child_by_field_name("object");
        }
        if let Some(root) = root.filter(|root| root.kind() == "identifier")
            && let Some(held) = state.get_mut(self.context.text(root))
        {
            *held = built.clone();
        }
    }

    fn created(&mut self, node: Node<'a>, state: &mut State<Value>) -> Value {
        let context = self.context;
        let arguments = self.arguments(node, state);
        let class = node.child_by_field_name("type").and_then(|written| {
            let text = context.text(written).split('<').next().unwrap_or_default();
            context.resolver.class_name(node, text)
        });
        let Some(class) = class else {
            return Value::Clean;
        };
        match class.as_str() {
            "java.lang.StringBuilder" | "java.lang.StringBuffer" => {
                return Value::Builder(arguments.first().and_then(|(_, value)| value.taint().cloned()));
            }
            "java.io.PrintWriter" if matches!(arguments.first(), Some((_, Value::Stream))) => return Value::Writer,
            _ => {}
        }
        if FILES.contains(&class.as_str()) {
            self.file(node, arguments.first());
        }
        if servlet(&class, "http.Cookie") {
            for argument in &arguments {
                self.sink(COOKIE, node, Some(argument));
            }
        }
        Value::Clean
    }

    fn assigned(&mut self, node: Node<'a>, state: &mut State<Value>) -> Value {
        let (Some(left), Some(right)) = (node.child_by_field_name("left"), node.child_by_field_name("right")) else {
            return Value::Clean;
        };
        let appends = node
            .child_by_field_name("operator")
            .is_some_and(|operator| self.context.text(operator) == "+=");
        let mut value = match appends {
            true => {
                let held = self.value(left, state);
                let added = self.value(right, state);
                joined_text(&held, &added)
            }
            false => self.value(right, state),
        };
        if let Value::Empty = value
            && appends
        {
            value = Value::Clean;
        }
        if let Some(field) = self.field_name(left) {
            if let Some(taint) = value.taint() {
                self.fields.insert(field.to_string(), taint.clone());
            }
        } else if left.kind() == "identifier" {
            state.insert(self.context.text(left).to_string(), value.clone());
        } else {
            self.value(left, state);
        }
        value
    }
}

/// The text `+` makes: the request value of the last part that holds one.
fn joined_text(left: &Value, right: &Value) -> Value {
    right.taint().or_else(|| left.taint()).map_or(Value::Clean, derived)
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
                    .map_or(Value::Clean, |name| self.field(name, node)),
            },
            "field_access" => {
                if let Some(object) = node.child_by_field_name("object") {
                    self.value(object, state);
                }
                self.field_name(node)
                    .map_or(Value::Clean, |name| self.field(name, node))
            }
            "string_literal" if context.text(node) == "\"\"" => Value::Empty,
            "parenthesized_expression" => node
                .named_child(0)
                .map_or(Value::Clean, |inner| self.value(inner, state)),
            "cast_expression" => node
                .child_by_field_name("value")
                .map_or(Value::Clean, |inner| self.value(inner, state)),
            "method_invocation" => self.called(node, state),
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

    /// An empty text changes nothing about a request value; any other makes it derived.
    fn join(&self, left: &Value, right: &Value) -> Value {
        match (left, right) {
            (Value::Tainted(one), Value::Tainted(two)) => Value::Tainted(Taint {
                direct: one.direct && two.direct,
                ..two.clone()
            }),
            (Value::Tainted(taint), Value::Empty) | (Value::Empty, Value::Tainted(taint)) => {
                Value::Tainted(taint.clone())
            }
            (Value::Tainted(taint), _) | (_, Value::Tainted(taint)) => derived(taint),
            (Value::Writer, Value::Writer) => Value::Writer,
            (Value::Stream, Value::Stream) => Value::Stream,
            (Value::Empty, Value::Empty) => Value::Empty,
            (Value::Builder(one), Value::Builder(two)) => Value::Builder(one.clone().or_else(|| two.clone())),
            _ => Value::Clean,
        }
    }

    fn declare(&mut self, name: Node<'a>, value: Option<Value>, state: &mut State<Value>) {
        state.insert(self.context.text(name).to_string(), value.unwrap_or(Value::Clean));
    }
}
