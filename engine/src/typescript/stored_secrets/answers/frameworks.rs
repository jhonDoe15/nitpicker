//! Route registrations, procedures and the writes that send something.
use crate::typescript::stored_secrets::eval::{Frame, Machine};
use crate::typescript::stored_secrets::state::answering::{Answering, Entry};
use crate::typescript::stored_secrets::value::{Closure, Object, Responder, Schema, Value};
use crate::typescript::syntax::{Kind, Node, Pattern};
use std::sync::Arc;

const VERBS: &[&str] = &["get", "post", "put", "patch", "delete", "all", "options", "head"];

/// Whether the call is made on an app or a router.
fn is_router(object: &Node, first: &Node) -> bool {
    let path = matches!(&first.kind, Kind::Text(path) if path.starts_with('/') || path == "*");
    let name = match &object.kind {
        Kind::Name(name) | Kind::Member(_, name) => name.to_lowercase(),
        _ => String::new(),
    };
    path || matches!(name.as_str(), "app" | "router" | "server" | "fastify" | "api") || name.ends_with("router")
}

fn chained_output(node: &Node) -> Option<&Node> {
    match &node.kind {
        Kind::Call(callee, arguments) => match &callee.kind {
            Kind::Member(_, name) if name == "output" => arguments.first(),
            Kind::Member(object, _) => chained_output(object),
            _ => None,
        },
        Kind::Member(object, _) => chained_output(object),
        _ => None,
    }
}

fn is_function(node: &Node) -> bool {
    matches!(
        node.kind,
        Kind::Function(_) | Kind::Name(_) | Kind::Member(..) | Kind::Call(..)
    )
}

/// Whether the call registers a route: on an app or a router, or on what `route()` gives.
fn is_route(object: &Node, nodes: &[Node]) -> bool {
    let routed = matches!(&object.kind, Kind::Call(inner, _)
        if matches!(&inner.kind, Kind::Member(_, route) if route == "route"));
    routed || nodes.len() >= 2 && nodes.first().is_some_and(|first| is_router(object, first))
}

/// What stands between the path and the handler of a route.
fn middle_of(nodes: &[Node]) -> &[Node] {
    let start = usize::from(matches!(
        nodes.first(),
        Some(Node {
            kind: Kind::Text(_),
            ..
        })
    ));
    nodes.get(start..nodes.len().saturating_sub(1)).unwrap_or_default()
}

/// Whether the call is `procedure.query(handler)` of tRPC.
fn is_procedure(object: &Node, name: &str, nodes: &[Node]) -> bool {
    matches!(name, "query" | "mutation" | "subscription") && object.root().ends_with("rocedure") && nodes.len() == 1
}

impl Machine<'_> {
    /// The call, if it hands a handler to a framework.
    pub fn framework(&mut self, frame: &mut Frame, callee: &Node, nodes: &[Node]) -> Option<Value> {
        match &callee.kind {
            Kind::Name(name) if matches!(name.as_str(), "defineEventHandler" | "eventHandler") => {
                Some(self.handled(frame, nodes.first()?, Answering::default()))
            }
            Kind::Member(object, name) => self.member_framework(frame, (object, name), nodes),
            _ => None,
        }
    }

    fn member_framework(&mut self, frame: &mut Frame, (object, name): (&Node, &str), nodes: &[Node]) -> Option<Value> {
        if name == "handler" && object.root() == "createServerFn" {
            return Some(self.handled(frame, nodes.last()?, Answering::default()));
        }
        if is_procedure(object, name, nodes) {
            let answering = self.output(frame, object);
            return Some(self.handled(frame, &nodes[0], answering));
        }
        if name == "deserializeUser" && object.root() == "passport" {
            return self.deserializer(frame, nodes);
        }
        if !VERBS.contains(&name) {
            return None;
        }
        let handler = nodes.last().filter(|node| is_function(node))?;
        if !is_route(object, nodes) {
            return None;
        }
        self.route(frame, middle_of(nodes), handler);
        Some(Value::Unknown)
    }

    fn deserializer(&mut self, frame: &mut Frame, nodes: &[Node]) -> Option<Value> {
        if let Value::Function(closure) = self.eval(frame, nodes.first()?) {
            self.facts.deserialized = true;
            self.invoke(&closure, &[Value::Unknown, Value::Done], false);
        }
        Some(Value::Unknown)
    }

    fn output(&mut self, frame: &mut Frame, chain: &Node) -> Answering {
        let Some(schema) = chained_output(chain) else {
            return Answering::default();
        };
        match self.eval(frame, schema) {
            Value::Schema(schema) => Answering {
                keep: Some(*schema),
                ..Answering::default()
            },
            _ => Answering {
                silent: true,
                ..Answering::default()
            },
        }
    }

    /// Queues a handler whose return value is the answer.
    fn handled(&mut self, frame: &mut Frame, handler: &Node, answering: Answering) -> Value {
        let value = self.eval(frame, handler);
        if let Value::Function(closure) = &value {
            let arguments = Vec::new();
            self.enqueue(Entry {
                closure: closure.clone(),
                arguments,
                answers: true,
                answering,
            });
        }
        value
    }

    /// The `properties` that a Fastify route writes its answer with.
    fn response_schema(&mut self, options: &Value) -> Option<Schema> {
        let schema = self.entry(options, "schema")?;
        let response = self.entry(&schema, "response")?;
        let Value::Ref(id) = response else {
            return None;
        };
        let Object::Record { fields, .. } = self.heap.get(id) else {
            return None;
        };
        let success = fields
            .iter()
            .find(|(status, _)| status.starts_with('2'))
            .map(|(_, value)| value.clone())?;
        let extra = matches!(self.entry(&success, "additionalProperties"), Some(Value::Flag(true)));
        let properties = self.entry(&success, "properties")?;
        let keys = self.entries(&properties)?.into_iter().map(|(key, _)| key).collect();
        Some(Schema::Object(keys, extra))
    }

    fn route(&mut self, frame: &mut Frame, middle: &[Node], handler: &Node) {
        let request = self.heap.record(Vec::new());
        let Value::Ref(id) = request else {
            return;
        };
        let request = Value::Request(id);
        let mut answering = Answering::default();
        for node in middle {
            self.middleware(frame, node, (&request, &mut answering));
        }
        if let Value::Function(closure) = self.eval(frame, handler) {
            self.enqueue_handler(closure, request, answering);
        }
    }

    /// What one middleware of a route does to its request and its answer.
    fn middleware(&mut self, frame: &mut Frame, node: &Node, (request, answering): (&Value, &mut Answering)) {
        match self.eval(frame, node) {
            Value::Function(closure) => {
                let response = Value::Responder(Responder::Express);
                self.invoke(&closure, &[request.clone(), response, Value::Unknown], false);
            }
            options @ Value::Ref(_) if self.entry(&options, "schema").is_some() => {
                answering.keep = self.response_schema(&options);
                answering.silent = answering.keep.is_none();
            }
            _ => self.put(request, "user", &Value::Unknown),
        }
    }

    fn enqueue_handler(&mut self, closure: Arc<Closure>, request: Value, answering: Answering) {
        let names: Vec<&str> = closure
            .function
            .params
            .iter()
            .map(|param| match &param.pattern {
                Pattern::Name(name) => name.as_str(),
                _ => "",
            })
            .collect();
        let first = match names.first().copied() {
            Some("ctx" | "c") => Value::Responder(Responder::Context),
            _ => request,
        };
        let answers = names.len() <= 1 || names[1] == "reply";
        let arguments = vec![first, Value::Responder(Responder::Express)];
        self.enqueue(Entry {
            closure,
            arguments,
            answers,
            answering,
        });
    }

    pub fn enqueue(&mut self, entry: Entry) {
        self.queued
            .insert(std::sync::Arc::as_ptr(&entry.closure.function) as usize);
        self.queue.push(entry);
    }

    /// `res.json(x)`, `socket.emit(name, x)`, `cookies().set(name, x)` and the rest of what a response offers.
    pub fn respond(&mut self, frame: &mut Frame, (kind, name): (Responder, &str), nodes: &[Node]) -> Value {
        let sent: &[Node] = match (kind, name) {
            (Responder::Express | Responder::Context, "json" | "send" | "end" | "jsonp" | "write") => {
                nodes.get(..nodes.len().min(1)).unwrap_or_default()
            }
            (Responder::Express | Responder::Context, "cookie") | (Responder::Cookies, "set") => {
                nodes.get(1..nodes.len().min(2)).unwrap_or_default()
            }
            (Responder::Socket, "emit") => nodes.get(1..).unwrap_or_default(),
            (Responder::Socket, "on") => {
                self.listen(frame, nodes);
                return Value::Responder(kind);
            }
            _ => {
                self.arguments_of(frame, nodes);
                return Value::Responder(kind);
            }
        };
        for node in sent {
            self.answer(frame, node);
        }
        Value::Responder(kind)
    }

    fn arguments_of(&mut self, frame: &mut Frame, nodes: &[Node]) {
        for node in nodes {
            self.eval(frame, node);
        }
    }

    fn listen(&mut self, frame: &mut Frame, nodes: &[Node]) {
        let connection = matches!(nodes.first(), Some(Node { kind: Kind::Text(event), .. }) if event == "connection");
        let Some(node) = nodes.last() else {
            return;
        };
        if let Value::Function(closure) = self.eval(frame, node) {
            let arguments = if connection {
                vec![Value::Responder(Responder::Socket)]
            } else {
                Vec::new()
            };
            let answering = Answering::default();
            self.enqueue(Entry {
                closure,
                arguments,
                answers: false,
                answering,
            });
        }
    }

    /// A write that sends: `ctx.body = row`, `session.user = row`, or one that defines a `toJSON`.
    pub fn written(&mut self, frame: &mut Frame, (object, name): (&Value, &str), value: &Node) -> Option<Value> {
        match object {
            Value::Responder(Responder::Context) if name == "body" => Some(self.answer(frame, value)),
            Value::Session => Some(self.answer(frame, value)),
            Value::Column(model, part) if name == "toJSON" && matches!(part.as_str(), "methods" | "prototype") => {
                let model = model.clone();
                let found = self.eval(frame, value);
                self.written_by(&model, &found, false);
                Some(Value::Unknown)
            }
            _ => None,
        }
    }
}
