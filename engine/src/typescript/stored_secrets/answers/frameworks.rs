//! Route registrations, procedures and the writes that send something.
use super::{Answering, Entry};
use crate::typescript::stored_secrets::eval::{Frame, Machine};
use crate::typescript::stored_secrets::value::{Object, Responder, Schema, Value};
use crate::typescript::syntax::{Kind, Node};

const VERBS: &[&str] = &["get", "post", "put", "patch", "delete", "all", "options", "head"];

fn root(node: &Node) -> &str {
    match &node.kind {
        Kind::Name(name) => name,
        Kind::Member(object, _) | Kind::Call(object, _) => root(object),
        _ => "",
    }
}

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

impl Machine<'_> {
    /// The call, if it hands a handler to a framework.
    pub fn framework(&mut self, frame: &mut Frame, callee: &Node, nodes: &[Node], at: u32) -> Option<Value> {
        let _ = at;
        match &callee.kind {
            Kind::Name(name) if matches!(name.as_str(), "defineEventHandler" | "eventHandler") => {
                Some(self.handled(frame, nodes.first()?, Answering::default()))
            }
            Kind::Member(object, name) if name == "handler" && root(object) == "createServerFn" => {
                Some(self.handled(frame, nodes.last()?, Answering::default()))
            }
            Kind::Member(object, name)
                if matches!(name.as_str(), "query" | "mutation" | "subscription")
                    && root(object).ends_with("rocedure")
                    && nodes.len() == 1 =>
            {
                let answering = self.output(frame, object);
                Some(self.handled(frame, &nodes[0], answering))
            }
            Kind::Member(object, name) if name == "deserializeUser" && root(object) == "passport" => {
                if let Value::Function(closure) = self.eval(frame, nodes.first()?) {
                    self.invoke(&closure, &[Value::Unknown, Value::Done], false);
                }
                Some(Value::Unknown)
            }
            Kind::Member(object, name) if VERBS.contains(&name.as_str()) => {
                let handler = nodes.last().filter(|node| is_function(node))?;
                let first = nodes.first()?;
                let routed = matches!(&object.kind, Kind::Call(inner, _)
                    if matches!(&inner.kind, Kind::Member(_, route) if route == "route"));
                if !(routed || nodes.len() >= 2 && is_router(object, first)) {
                    return None;
                }
                let middle: &[Node] = match first.kind {
                    Kind::Text(_) => &nodes[1..nodes.len() - 1],
                    _ => &nodes[..nodes.len() - 1],
                };
                self.route(frame, middle, handler);
                Some(Value::Unknown)
            }
            _ => None,
        }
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
        let response = Value::Responder(Responder::Express);
        let mut answering = Answering::default();
        for node in middle {
            match self.eval(frame, node) {
                Value::Function(closure) => {
                    let next = Value::Unknown;
                    self.invoke(&closure, &[request.clone(), response.clone(), next], false);
                }
                options @ Value::Ref(_) if self.entry(&options, "schema").is_some() => {
                    answering.keep = self.response_schema(&options);
                    answering.silent = answering.keep.is_none();
                }
                _ => {
                    self.put(&request, "user", Value::Unknown);
                }
            }
        }
        let Value::Function(closure) = self.eval(frame, handler) else {
            return;
        };
        let names: Vec<String> = closure
            .function
            .params
            .iter()
            .map(|param| match &param.pattern {
                crate::typescript::syntax::Pattern::Name(name) => name.clone(),
                _ => String::new(),
            })
            .collect();
        let first = match names.first().map(String::as_str) {
            Some("ctx" | "c") => Value::Responder(Responder::Context),
            _ => request,
        };
        let answers = names.len() <= 1 || names[1] == "reply";
        let arguments = vec![first, response];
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
    pub fn respond(&mut self, frame: &mut Frame, kind: Responder, name: &str, nodes: &[Node]) -> Value {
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
            let arguments = match connection {
                true => vec![Value::Responder(Responder::Socket)],
                false => Vec::new(),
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
    pub fn written(&mut self, frame: &mut Frame, object: &Value, name: &str, value: &Node) -> Option<Value> {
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
