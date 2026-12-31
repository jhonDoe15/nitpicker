//! What `new` gives.
use super::Given;
use crate::typescript::stored_secrets::eval::{Frame, Machine};
use crate::typescript::stored_secrets::state::query::{Site, written};
use crate::typescript::stored_secrets::value::{Library, Responder, Value};
use crate::typescript::syntax::Node;
use std::sync::Arc;

impl Machine<'_> {
    pub(in crate::typescript::stored_secrets::eval) fn construct(
        &mut self,
        frame: &mut Frame,
        callee: &Node,
        nodes: &[Node],
    ) -> Value {
        let target = self.eval(frame, callee);
        let arguments = self.arguments(frame, nodes);
        let given = Given {
            callee,
            nodes,
            arguments: &arguments,
        };
        match &target {
            Value::Class(class, module) => self.instance(class, *module, &arguments),
            Value::Model(model) => self.new_row(frame, model, callee),
            Value::Package(source, path) => self.new_of_package(frame, (source, path), given),
            _ => Value::Unknown,
        }
    }

    fn new_row(&mut self, frame: &Frame, model: &str, callee: &Node) -> Value {
        let name = self.named.get(model).map_or(model, String::as_str);
        match self.models.find(Library::Mongoose, name).cloned() {
            Some(model) => self.created(&model, &Site::new(&written(callee), frame.module)),
            None => Value::Unknown,
        }
    }

    fn new_of_package(&mut self, frame: &mut Frame, (source, path): (&Arc<str>, &str), given: Given) -> Value {
        match path.rsplit('.').next().unwrap_or_default() {
            "PrismaClient" => {
                let options = given.arguments.first().cloned().unwrap_or(Value::Unknown);
                self.prisma_client(&options)
            }
            "Schema" => self.new_schema(given),
            "Server" if &**source == "socket.io" => Value::Responder(Responder::Socket),
            "Response" | "NextResponse" => {
                if let Some(node) = given.nodes.first() {
                    self.answer(frame, node);
                }
                Value::Unknown
            }
            "SignJWT" => {
                if let Some(node) = given.nodes.first() {
                    self.token(frame, node);
                }
                Value::Package(source.clone(), "SignJWT".to_string())
            }
            _ => Value::Unknown,
        }
    }

    fn transform(&self, given: Given, option: &str) -> Option<Value> {
        let options = given.arguments.get(1).and_then(|options| self.entry(options, option));
        options.and_then(|options| self.entry(&options, "transform"))
    }

    /// `new Schema(definition, options)` of Mongoose.
    fn new_schema(&mut self, given: Given) -> Value {
        let schema = self.mongoose_schema(given.nodes.first());
        if let (Value::Model(key), Some(transform)) = (&schema, self.transform(given, "toJSON")) {
            self.written_by(key, &transform, true);
        }
        if let (Value::Model(key), Some(transform)) = (&schema, self.transform(given, "toObject")) {
            self.stripped_by(key, &transform);
        }
        schema
    }
}
