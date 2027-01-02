//! `FindSqlInjection`: a text that is not a constant run as SQL through `java.sql`. A literal, a compile-time
//! constant, a static `String` field, a parameter handed on unchanged and a builder that only took such texts are
//! taken as constant. A method that hands a parameter of its own to such a call is a sink for its callers, across
//! the run. One finding is given for each pattern and priority of a method.
mod concat;
mod domain;
mod text;

use super::super::Context;
use super::super::idioms::Compiled;
use super::super::idioms::encoding::written_owner;
use super::super::taint::lines::line;
use super::run::{Method, Passed, Target};
use super::sinks::servlet;
use super::walk::{Domain, State, walk};
use crate::engine::finding::Finding;
use crate::engine::source::named_children;
use crate::java::types::model::Type;
use text::Built;
use tree_sitter::Node;

pub(super) const EXECUTE: &str = "SQL_NONCONSTANT_STRING_PASSED_TO_EXECUTE";
const PREPARE: &str = "SQL_PREPARED_STATEMENT_GENERATED_FROM_NONCONSTANT_STRING";
pub const PATTERNS: &[&str] = &[EXECUTE, PREPARE];
pub const MARKS: &[&str] = &["java.sql"];
const READS: &[&str] = &[
    "getParameter",
    "getParameterValues",
    "getQueryString",
    "getHeader",
    "getRequestURI",
];
const RUNS: &[&str] = &[
    "execute",
    "executeQuery",
    "executeUpdate",
    "executeLargeUpdate",
    "addBatch",
];
/// The first release whose javac writes `invokedynamic` for string concatenation.
const INDY: u32 = 9;

#[derive(Clone)]
pub enum Value {
    /// A constant `String`.
    Text(String),
    Safe,
    Parameter(String),
    /// A text that is not constant, with what is known of its constant parts.
    Unsafe(Built),
    Builder(Built),
}

impl Value {
    fn unknown() -> Value {
        Value::Unsafe(Built::unknown())
    }

    /// The priority the value is reported at where it is run.
    fn reported(&self) -> Option<u8> {
        match self {
            Value::Unsafe(built) => Some(built.priority()),
            Value::Builder(built) => built.reported(),
            _ => None,
        }
    }
}

struct Sql<'c, 'a> {
    context: &'c Context<'a>,
    own: &'c str,
    label: String,
    method: Option<Method>,
    /// The names of the method's parameters, in order.
    parameters: Vec<String>,
    passed: &'c Passed,
    /// A request was read earlier in the method.
    read: bool,
    /// A text that is not constant was put together after that: every later finding is one priority higher.
    raised: bool,
}

pub fn check<'a>(context: &Context<'a>, own: &str, methods: &[Compiled<'a>], passed: &Passed) {
    for method in methods {
        let Some(body) = super::body(method) else {
            continue;
        };
        let parameters = super::parameters(context, method.member);
        let mut sql = Sql {
            context,
            own,
            label: method.label.clone(),
            method: super::method(context, own, method.member, parameters.len()),
            parameters,
            passed,
            read: false,
            raised: false,
        };
        walk(&mut sql, body, State::new());
    }
}

impl<'a> Sql<'_, 'a> {
    fn plus(&self, node: Node<'a>) -> bool {
        node.child_by_field_name("operator")
            .is_some_and(|operator| self.context.text(operator) == "+")
            && matches!(
                self.context.resolver.type_of(node).map(|kind| kind.erased()),
                Some(Type::Class(class, _)) if class == "java.lang.String"
            )
    }

    /// Where a parameter of the method stands, when the value is that parameter as handed in.
    fn parameter(&self, value: &Value) -> Option<(Method, usize)> {
        let Value::Parameter(name) = value else {
            return None;
        };
        let at = self.parameters.iter().position(|parameter| parameter == name)?;
        self.method.clone().map(|method| (method, at))
    }

    fn called(&mut self, node: Node<'a>, state: &mut State<Value>) -> Value {
        let context = self.context;
        let object = node.child_by_field_name("object");
        let receiver = object.map(|object| self.value(object, state));
        let Some(name) = node.child_by_field_name("name").map(|name| context.text(name)) else {
            return Value::unknown();
        };
        let arguments: Vec<Node> = node
            .child_by_field_name("arguments")
            .map_or_else(Vec::new, named_children);
        if let Some(Value::Builder(mut built)) = receiver {
            if name == "append" && arguments.len() == 1 {
                let part = self.part(arguments[0], state, false);
                built.append(&part);
                self.rebuild(object, built, state);
                return Value::Builder(built);
            }
            if name == "toString" {
                self.raised |= self.read && built.unsafe_part;
                return built.reported().map_or(Value::Safe, |_| Value::Unsafe(built));
            }
        }
        let values: Vec<Value> = arguments.iter().map(|argument| self.value(*argument, state)).collect();
        self.read |= READS.contains(&name)
            && written_owner(context, self.own, node).is_some_and(|owner| servlet(&owner, "http.HttpServletRequest"));
        let pattern = written_owner(context, self.own, node).and_then(|owner| match owner.as_str() {
            "java.sql.Statement" if RUNS.contains(&name) => Some(EXECUTE),
            "java.sql.Connection" if name == "prepareStatement" => Some(PREPARE),
            _ => None,
        });
        match pattern {
            Some(pattern) => {
                if let Some(first) = values.first() {
                    self.sink(node, Target::Known(pattern), first);
                }
            }
            None if values
                .iter()
                .any(|value| matches!(value, Value::Parameter(_)) || value.reported().is_some()) =>
            {
                if let Some(call) = context.resolver.resolve_call(node) {
                    for (at, value) in values.iter().enumerate() {
                        let callee = Method {
                            class: call.declaring.clone(),
                            name: name.to_string(),
                            arity: call.method.parameters.len(),
                        };
                        self.sink(node, Target::Passed(callee, at), value);
                    }
                }
            }
            None => {}
        }
        Value::unknown()
    }

    /// A value handed to a sink, or to a method that may turn out to be one.
    fn sink(&mut self, node: Node<'a>, target: Target, value: &Value) {
        if let Some((method, at)) = self.parameter(value) {
            self.passed.pass((method, at), target);
        } else if let Some(priority) = value.reported() {
            let priority = priority.saturating_sub(u8::from(self.raised)).max(1);
            self.report(node, target, priority);
        }
    }

    fn report(&mut self, at: Node<'a>, target: Target, priority: u8) {
        let at_line = line(self.context, at);
        let found = [EXECUTE, PREPARE].map(|pattern| {
            if !self.context.wants(&[pattern]) {
                return None;
            }
            let message = match pattern {
                EXECUTE => format!(
                    "{} passes a nonconstant String to an execute or addBatch method on an SQL statement",
                    self.label
                ),
                _ => format!(
                    "A prepared statement is generated from a nonconstant String in {}",
                    self.label
                ),
            };
            let place = super::super::place::function(&self.label);
            let found = self
                .context
                .finding_listed(pattern, at, at_line, message, place, Vec::new());
            found.map(|finding| Finding {
                priority: Some(priority),
                ..finding
            })
        });
        let method = (self.context.file.path.clone(), self.label.clone());
        self.passed.note(method, target, priority, found);
    }

    fn rebuild(&self, object: Option<Node<'a>>, built: Built, state: &mut State<Value>) {
        let mut root = object;
        while let Some(node) = root.filter(|node| node.kind() == "method_invocation") {
            root = node.child_by_field_name("object");
        }
        if let Some(root) = root.filter(|root| root.kind() == "identifier")
            && let Some(held) = state.get_mut(self.context.text(root))
        {
            *held = Value::Builder(built);
        }
    }

    fn created(&mut self, node: Node<'a>, state: &mut State<Value>) -> Value {
        let context = self.context;
        let arguments: Vec<Node> = node
            .child_by_field_name("arguments")
            .map_or_else(Vec::new, named_children);
        let builder = node
            .child_by_field_name("type")
            .is_some_and(|written| matches!(context.text(written), "StringBuilder" | "StringBuffer"));
        if !builder {
            for argument in arguments {
                self.value(argument, state);
            }
            return Value::unknown();
        }
        let mut built = Built::default();
        if let Some(argument) = arguments.first() {
            let part = self.part(*argument, state, false);
            built.start(&part);
        }
        Value::Builder(built)
    }
}
