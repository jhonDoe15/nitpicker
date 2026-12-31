//! Instances of the project's classes, and the models that code declares.
use crate::typescript::stored_secrets::eval::{Frame, Machine};
use crate::typescript::stored_secrets::models::{Model, classes, mongoose};
use crate::typescript::stored_secrets::state::query::{Selection, Site};
use crate::typescript::stored_secrets::value::{Client, Flavour, Library, Object, Value};
use crate::typescript::syntax::{Class, Function, Kind, Node, Param, Pattern};
use std::collections::HashSet;
use std::sync::Arc;

/// The class name in `Repository<User>` or `Model<User>`.
fn repository(param: &Param) -> Option<String> {
    param.of.argument.clone().filter(|_| param.of.name == "Repository")
}

impl Machine<'_> {
    /// What the constructor of a Nest provider is given for one parameter.
    fn injected(&mut self, module: usize, param: &Param, depth: usize) -> Value {
        if let Some(of) = repository(param) {
            return Value::Client(Client::Repository(of));
        }
        for one in &param.decorators {
            let (name, arguments) = classes::decorator(one);
            if name == "InjectModel"
                && let Some(Node {
                    kind: Kind::Member(model, _),
                    ..
                }) = arguments.first()
                && let Kind::Name(model) = &model.kind
            {
                return Value::Model(model.clone());
            }
        }
        if param.of.name.is_empty() || depth > 3 {
            return Value::Unknown;
        }
        let frame = self.frame_of(module);
        match self.lookup(&frame, &param.of.name) {
            Value::Class(class, module) => match class.parent.as_deref() {
                Some("PrismaClient") => Value::Client(Client::Prisma(Vec::new())),
                _ => self.built((&class, module), &[], depth + 1),
            },
            Value::Package(source, path) if path == "JwtService" => Value::Package(source, path),
            _ => Value::Unknown,
        }
    }

    pub fn instance(&mut self, class: &Arc<Class>, module: usize, arguments: &[Value]) -> Value {
        self.built((class, module), arguments, 0)
    }

    fn built(&mut self, (class, module): (&Arc<Class>, usize), arguments: &[Value], depth: usize) -> Value {
        let object = Object::Instance {
            class: class.clone(),
            module,
            fields: Vec::new(),
        };
        let this = self.heap.add(object);
        let constructor = class.methods.iter().find(|method| method.name == "constructor");
        if let Some(constructor) = constructor.cloned() {
            let given = self.given((module, depth), &constructor.params, arguments);
            self.keep_properties(&this, &constructor.params, &given);
            self.run_constructor((&constructor, module), &this, &given);
        }
        this
    }

    /// The arguments of a constructor, with what Nest injects for those that are not given.
    fn given(&mut self, (module, depth): (usize, usize), params: &[Param], arguments: &[Value]) -> Vec<Value> {
        let mut given = arguments.to_vec();
        for param in params.iter().skip(given.len()) {
            let found = self.injected(module, param, depth);
            given.push(found);
        }
        given
    }

    fn keep_properties(&mut self, this: &Value, params: &[Param], given: &[Value]) {
        for (param, value) in params.iter().zip(given) {
            if let (true, Pattern::Name(name)) = (param.is_property, &param.pattern) {
                self.put(this, name, value);
            }
        }
    }

    fn run_constructor(&mut self, (constructor, module): (&Arc<Function>, usize), this: &Value, given: &[Value]) {
        let mut frame = self.frame_of(module);
        frame.this = Some(this.clone());
        if let Value::Function(closure) = frame.closure(constructor.clone()) {
            self.invoke(&closure, given, false);
        }
    }

    /// `new Schema({...})`, kept under a name of its own.
    pub(in crate::typescript::stored_secrets::eval) fn mongoose_schema(&mut self, definition: Option<&Node>) -> Value {
        let name = format!("schema#{}", self.models.all().len());
        self.models.add(mongoose::schema(&name, definition));
        Value::Model(name)
    }

    /// A table is known by the name of the variable that holds it.
    pub(in crate::typescript::stored_secrets::eval) fn rename(&mut self, key: &str, name: &str) {
        if key.starts_with("table#")
            && let Some(model) = self.models.find_mut(Library::Drizzle, key)
        {
            model.name = name.to_string();
            self.named.insert(key.to_string(), name.to_string());
        }
    }

    pub(in crate::typescript::stored_secrets::eval) fn resolved(&self, key: &str) -> String {
        if key.starts_with("table#") {
            self.named.get(key).cloned().unwrap_or_else(|| key.to_string())
        } else {
            key.to_string()
        }
    }

    /// Which secrets a row of the model keeps once `written` has made it into JSON: its `toJSON`, or the
    /// `transform` of one.
    pub fn written_by(&mut self, model: &str, written: &Value, transform: bool) {
        let name = self.named.get(model).cloned().unwrap_or_else(|| model.to_string());
        let found = [Library::Mongoose, Library::Sequelize, Library::TypeOrm]
            .iter()
            .find_map(|library| self.models.find(*library, &name).cloned());
        let Some(model) = found else {
            return;
        };
        let secrets: Vec<String> = model.secrets().iter().map(|column| column.name.clone()).collect();
        let row = self.full_row(&model, &secrets);
        let kept = self.writes(written, row, transform);
        let kept = kept.map_or_else(Vec::new, |value| self.exposed(&value, false));
        let kept: HashSet<String> = kept.into_iter().map(|one| one.column).collect();
        let gone = secrets.into_iter().filter(|secret| !kept.contains(secret));
        let gone: Vec<String> = gone.collect();
        if let Some(model) = self.models.find_mut(model.library, &name) {
            model.unwritten.extend(gone);
        }
    }

    /// A row with every secret on it, as a plain object.
    fn full_row(&mut self, model: &Model, secrets: &[String]) -> Value {
        let mut plain = model.clone();
        plain.unwritten.clear();
        let all = Selection {
            added: secrets.to_vec(),
            ..Selection::default()
        };
        let row = self.fetch(&plain, &all, &Site::new("", 0));
        if let Value::Ref(id) = row
            && let Object::Row(row) = self.heap.get_mut(id)
        {
            row.flavour = Flavour::Plain;
        }
        row
    }

    /// What `written` gives for `row`.
    fn writes(&mut self, written: &Value, row: Value, transform: bool) -> Option<Value> {
        let Value::Function(closure) = written else {
            return None;
        };
        let mut closure = (**closure).clone();
        closure.this = Some(Box::new(row.clone()));
        let arguments = if transform {
            vec![Value::Unknown, row.clone()]
        } else {
            Vec::new()
        };
        match self.invoke(&closure, &arguments, false) {
            Value::Unknown | Value::Empty if transform => Some(row),
            Value::Unknown | Value::Empty => None,
            returned => Some(returned),
        }
    }

    /// The `transform` of `toObject`, which only an explicit `toObject()` runs.
    pub fn stripped_by(&mut self, model: &str, transform: &Value) {
        let before = self.models.find(Library::Mongoose, model);
        let before = before.map_or(0, |model| model.unwritten.len());
        self.written_by(model, transform, true);
        if let Some(model) = self.models.find_mut(Library::Mongoose, model) {
            let gone = model.unwritten.split_off(before);
            model.stripped.extend(gone);
        }
    }

    /// A frame for code that runs in the module of `frame`.
    pub fn inner(&mut self, frame: &Frame) -> Frame {
        let mut inner = self.frame_of(frame.module);
        inner.scope = self.scope(Some(frame.scope));
        inner.this.clone_from(&frame.this);
        inner
    }
}
