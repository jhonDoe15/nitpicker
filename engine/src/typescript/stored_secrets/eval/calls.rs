//! What a call gives: a function of the project is run, a library is modelled, and anything else may have changed what
//! it was given.
use super::{Frame, Machine};
use crate::typescript::stored_secrets::libraries::{prisma::OPERATIONS, written};
use crate::typescript::stored_secrets::value::{Client, Library, Object, Responder, Value};
use crate::typescript::syntax::{Kind, Node};

/// Calls that read what they are given and change nothing.
const HARMLESS: &[&str] = &[
    "console", "logger", "log", "Boolean", "String", "Number", "Array", "Object", "JSON",
];

const DATABASES: &[&str] = &["prisma", "db", "database", "prismaClient", "tx"];

fn last_name(node: &Node) -> &str {
    match &node.kind {
        Kind::Name(name) | Kind::Member(_, name) => name,
        _ => "",
    }
}

pub fn root(node: &Node) -> &str {
    match &node.kind {
        Kind::Name(name) => name,
        Kind::Member(object, _) | Kind::Call(object, _) => root(object),
        _ => "",
    }
}

impl Machine<'_> {
    pub fn arguments(&mut self, frame: &mut Frame, nodes: &[Node]) -> Vec<Value> {
        nodes.iter().map(|node| self.eval(frame, node)).collect()
    }

    pub(super) fn call(&mut self, frame: &mut Frame, callee: &Node, nodes: &[Node]) -> Value {
        if let Some(found) = self.framework(frame, callee, nodes) {
            return found;
        }
        if let Kind::Member(object, name) = &callee.kind {
            if let Some(found) = self.database_call(frame, callee, object, name, nodes) {
                return found;
            }
            let receiver = self.eval(frame, object);
            if let Some(found) = self.declaring_method(frame, object, &receiver, name, nodes) {
                return found;
            }
            if let Value::Responder(kind) = receiver {
                return self.respond(frame, kind, name, nodes);
            }
            let arguments = self.arguments(frame, nodes);
            let query = written(callee);
            if let Some(found) = self.array_method(&receiver, name, &arguments) {
                return found;
            }
            if let Some(found) = self.library_method(frame, &receiver, name, &arguments, &query) {
                return found;
            }
            let target = self.member(&receiver, name);
            return self.apply(frame, callee, target, nodes, &arguments);
        }
        let target = self.eval(frame, callee);
        let arguments = self.arguments(frame, nodes);
        self.apply(frame, callee, target, nodes, &arguments)
    }

    /// Calls that a database is asked through, known by the chain of names.
    fn database_call(
        &mut self,
        frame: &mut Frame,
        callee: &Node,
        object: &Node,
        name: &str,
        nodes: &[Node],
    ) -> Option<Value> {
        let query = written(callee);
        if let Kind::Member(base, table) = &object.kind {
            if let Kind::Member(db, middle) = &base.kind
                && middle == "query"
                && matches!(name, "findMany" | "findFirst")
                && DATABASES.contains(&last_name(db))
            {
                let options = self.arguments(frame, nodes).into_iter().next().unwrap_or(Value::Empty);
                return Some(self.drizzle_relational(table, name == "findMany", &options, &query, frame.module));
            }
            if OPERATIONS.contains(&name) {
                let client = self.eval(frame, base);
                let prisma = match &client {
                    Value::Client(Client::Prisma(_)) => true,
                    Value::Client(_) | Value::Model(_) | Value::Ref(_) => false,
                    _ => DATABASES.contains(&last_name(base)),
                };
                if prisma {
                    let options = self.arguments(frame, nodes).into_iter().next().unwrap_or(Value::Empty);
                    let table = table.clone();
                    return Some(self.prisma_query(&client, &table, name, &options, (&query, frame.module)));
                }
            }
        }
        if matches!(name, "query" | "execute")
            && matches!(last_name(object), "pool" | "client" | "db" | "connection" | "conn")
        {
            let arguments = self.arguments(frame, nodes);
            let Some(Value::Text(sql)) = arguments.first() else {
                return Some(Value::Unknown);
            };
            let sql = sql.to_string();
            return Some(self.sql(&sql, &query, frame.module));
        }
        if DATABASES.contains(&last_name(object))
            && matches!(name, "select" | "selectDistinct" | "insert" | "update" | "delete")
        {
            let arguments = self.arguments(frame, nodes);
            return self.drizzle_start(name, &arguments, &query);
        }
        if matches!(name, "innerJoin" | "leftJoin" | "rightJoin" | "fullJoin") {
            let receiver = self.eval(frame, object);
            let arguments = self.arguments(frame, nodes);
            if let (Value::Ref(_), Some(Value::Model(table))) = (&receiver, arguments.first()) {
                return Some(self.drizzle_join(frame, &receiver, table, &query));
            }
        }
        if name == "getRepository" {
            let arguments = self.arguments(frame, nodes);
            if let Some(Value::Class(class, _)) = arguments.first() {
                return Some(Value::Client(Client::Repository(class.name.clone())));
            }
        }
        if name == "$transaction" {
            let arguments = self.arguments(frame, nodes);
            return Some(arguments.into_iter().next().unwrap_or(Value::Unknown));
        }
        if name == "$extends" {
            let client = self.eval(frame, object);
            let arguments = self.arguments(frame, nodes);
            return Some(self.prisma_extended(&client, arguments.first().unwrap_or(&Value::Unknown)));
        }
        None
    }

    /// Methods of lists and promises that hand their callback what the receiver holds.
    fn array_method(&mut self, receiver: &Value, name: &str, arguments: &[Value]) -> Option<Value> {
        let callback = arguments.first();
        let is_list = |machine: &Self| match receiver {
            Value::Ref(id) => matches!(machine.heap.get(*id), Object::List(_) | Object::Tuple(_)),
            _ => false,
        };
        match name {
            "repeat" | "padStart" | "padEnd" if matches!(receiver, Value::Text(_)) => Some(receiver.clone()),
            "forEach" if matches!(receiver, Value::Unknown) => {
                let Some(Value::Function(closure)) = callback else {
                    return None;
                };
                self.invoke(&closure.clone(), &[Value::Unknown], false);
                Some(Value::Empty)
            }
            "then" => {
                let Some(Value::Function(closure)) = callback else {
                    return Some(receiver.clone());
                };
                let found = self.invoke(&closure.clone(), std::slice::from_ref(receiver), false);
                Some(found)
            }
            "catch" | "finally" if !is_list(self) => Some(receiver.clone()),
            "map" | "forEach" | "filter" | "find" | "findLast" | "flatMap" | "sort" | "some" | "every"
            | "findIndex"
                if is_list(self) =>
            {
                let item = self.item(receiver);
                let second = matches!(name, "sort").then(|| item.clone()).unwrap_or(Value::Unknown);
                let found = match callback {
                    Some(Value::Function(closure)) => {
                        self.invoke(&closure.clone(), &[item.clone(), second, receiver.clone()], false)
                    }
                    _ => Value::Unknown,
                };
                Some(match name {
                    "map" => self.heap.list(found),
                    "flatMap" => {
                        let item = self.item(&found);
                        self.heap.list(item)
                    }
                    "filter" | "sort" => receiver.clone(),
                    "find" | "findLast" => item,
                    _ => Value::Unknown,
                })
            }
            _ => None,
        }
    }

    pub fn apply(
        &mut self,
        frame: &mut Frame,
        callee: &Node,
        target: Value,
        nodes: &[Node],
        arguments: &[Value],
    ) -> Value {
        match target {
            Value::Function(closure) => {
                let before = self.found.all.len();
                let found = self.invoke(&closure, arguments, false);
                self.relocate(frame, nodes, arguments, before);
                found
            }
            Value::Union(all) => {
                let each: Vec<Value> = all
                    .iter()
                    .map(|one| self.apply(frame, callee, one.clone(), nodes, arguments))
                    .collect();
                each.into_iter().fold(Value::Unknown, Value::union)
            }
            Value::Done => {
                if let Some(found) = arguments.get(1) {
                    let known = self.facts.user.take().unwrap_or(Value::Unknown);
                    self.facts.user = Some(Value::union(known, found.clone()));
                }
                Value::Unknown
            }
            Value::Package(source, path) => self
                .package(frame, &source, &path, nodes, arguments)
                .unwrap_or_else(|| self.unread(callee, arguments)),
            _ => self.unread(callee, arguments),
        }
    }

    /// A function that cannot be read may have changed its arguments, and runs the functions it is given.
    fn unread(&mut self, callee: &Node, arguments: &[Value]) -> Value {
        if HARMLESS.contains(&root(callee)) || HARMLESS.contains(&last_name(callee)) {
            return Value::Unknown;
        }
        let mut given = None;
        for argument in arguments {
            match argument {
                Value::Function(closure) => {
                    let arguments = self.arguments_for(&closure.function);
                    self.invoke(&closure.clone(), &arguments, false);
                    given = Some(argument.clone());
                }
                argument => self.blank(argument, 0),
            }
        }
        given.unwrap_or(Value::Unknown)
    }

    pub(super) fn construct(&mut self, frame: &mut Frame, callee: &Node, nodes: &[Node]) -> Value {
        let target = self.eval(frame, callee);
        let arguments = self.arguments(frame, nodes);
        match &target {
            Value::Class(class, module) => self.instance(class.clone(), *module, &arguments),
            Value::Model(model) => {
                let name = self.named.get(model).cloned().unwrap_or_else(|| model.clone());
                match self.models.find(Library::Mongoose, &name).cloned() {
                    Some(model) => self.created(&model, &written(callee), frame.module),
                    None => Value::Unknown,
                }
            }
            Value::Package(source, path) => {
                let name = path.rsplit('.').next().unwrap_or_default().to_string();
                match name.as_str() {
                    "PrismaClient" => {
                        let options = arguments.first().cloned().unwrap_or(Value::Unknown);
                        self.prisma_client(&options)
                    }
                    "Schema" => {
                        let schema = self.mongoose_schema(nodes.first());
                        let options = arguments.get(1).and_then(|options| self.entry(options, "toJSON"));
                        let transform = options.and_then(|options| self.entry(&options, "transform"));
                        if let (Value::Model(key), Some(transform)) = (&schema, transform) {
                            self.written_by(key, &transform, true);
                        }
                        let options = arguments.get(1).and_then(|options| self.entry(options, "toObject"));
                        let transform = options.and_then(|options| self.entry(&options, "transform"));
                        if let (Value::Model(key), Some(transform)) = (&schema, transform) {
                            self.stripped_by(key, &transform);
                        }
                        schema
                    }
                    "Server" if &**source == "socket.io" => Value::Responder(Responder::Socket),
                    "Response" | "NextResponse" => {
                        if let Some(node) = nodes.first() {
                            self.answer(frame, node);
                        }
                        Value::Unknown
                    }
                    "SignJWT" => {
                        if let Some(node) = nodes.first() {
                            self.token(frame, node);
                        }
                        Value::Package(source.clone(), "SignJWT".to_string())
                    }
                    _ => Value::Unknown,
                }
            }
            _ => Value::Unknown,
        }
    }
}
