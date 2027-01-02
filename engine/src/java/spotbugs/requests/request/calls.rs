//! The calls, constructions and assignments of a body, and the sinks among them.
use super::super::super::idioms::encoding::written_owner;
use super::super::super::taint::lines::line;
use super::super::run::Method;
use super::super::sinks::*;
use super::super::walk::{Domain, State};
use super::Request;
use super::value::{Taint, Value, derived, joined_text};
use tree_sitter::Node;

/// Stands for the priority in `given` of a call that waits to know whether it opens a file.
const PENDING: u8 = 0;

impl<'a> Request<'_, 'a> {
    pub(super) fn called(&mut self, node: Node<'a>, state: &mut State<Value>) -> Value {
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
        self.handed(node, &arguments);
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
                    self.plain |= arguments
                        .first()
                        .is_some_and(|(node, _)| context.text(*node) == "\"text/plain\"");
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

    pub(super) fn created(&mut self, node: Node<'a>, state: &mut State<Value>) -> Value {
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
        match FILES.contains(&class.as_str()) {
            true => self.file(node, arguments.first()),
            false => self.handed(node, &arguments),
        }
        if servlet(&class, "http.Cookie") {
            for argument in &arguments {
                self.sink(COOKIE, node, Some(argument));
            }
        }
        Value::Clean
    }

    /// Request values and parameters handed to a method or constructor, which may open the file they name.
    fn handed(&mut self, node: Node<'a>, arguments: &[(Node<'a>, Value)]) {
        if self.quiet
            || !arguments
                .iter()
                .any(|(_, value)| matches!(value, Value::Parameter(_) | Value::Tainted(_)))
        {
            return;
        }
        let resolver = self.context.resolver;
        let call = match node.kind() {
            "method_invocation" => resolver.resolve_call(node).zip(
                node.child_by_field_name("name")
                    .map(|name| self.context.text(name).to_string()),
            ),
            "explicit_constructor_invocation" => resolver
                .call_formals(node)
                .map(|(call, _)| (call, "<init>".to_string())),
            _ => resolver
                .resolve_constructor(node)
                .map(|call| (call, "<init>".to_string())),
        };
        let Some((call, name)) = call else {
            return;
        };
        let callee = Method {
            class: call.declaring.clone(),
            name,
            arity: call.method.parameters.len(),
        };
        for (at, (argument, value)) in arguments.iter().enumerate() {
            match value {
                Value::Parameter(parameter) => {
                    if let Some(method) = self.method.clone() {
                        self.files.pass((method, *parameter), (callee.clone(), at));
                    }
                }
                Value::Tainted(taint) => {
                    let pattern = if taint.direct { ABSOLUTE } else { RELATIVE };
                    let local = (argument.kind() == "identifier").then(|| self.context.text(*argument).to_string());
                    if self
                        .given
                        .insert((pattern, PENDING, taint.name.clone(), taint.source, local))
                        && let Some(found) = self.finding(pattern, node, taint.line, 2)
                    {
                        self.files.wait((callee.clone(), at), found);
                    }
                }
                _ => {}
            }
        }
    }

    /// `this(...)` or `super(...)`: the superclass may be one whose constructor opens a file.
    pub(super) fn chained(&mut self, node: Node<'a>, state: &mut State<Value>) -> Value {
        let arguments = self.arguments(node, state);
        let up = node
            .child_by_field_name("constructor")
            .is_some_and(|part| part.kind() == "super");
        let opens = up
            && self
                .context
                .resolver
                .index
                .superclasses(self.own)
                .iter()
                .any(|class| FILES.contains(&class.as_str()));
        match opens {
            true => self.file(node, arguments.first()),
            false => self.handed(node, &arguments),
        }
        Value::Clean
    }

    pub(super) fn assigned(&mut self, node: Node<'a>, state: &mut State<Value>) -> Value {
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
                self.fields.insert(field, taint.clone());
            }
        } else if left.kind() == "identifier" {
            state.insert(self.context.text(left).to_string(), value.clone());
        } else {
            self.value(left, state);
        }
        value
    }
}
