//! Instances of the project's classes, and the models that code declares.
use crate::typescript::stored_secrets::eval::{Frame, Machine};
use crate::typescript::stored_secrets::libraries::Selection;
use crate::typescript::stored_secrets::models::{classes, mongoose};
use crate::typescript::stored_secrets::value::{Client, Flavour, Library, Object, Value};
use crate::typescript::syntax::{Class, Kind, Node, Param, Pattern};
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
                _ => self.built(class, module, &[], depth + 1),
            },
            Value::Package(source, path) if path == "JwtService" => Value::Package(source, path),
            _ => Value::Unknown,
        }
    }

    pub fn instance(&mut self, class: Arc<Class>, module: usize, arguments: &[Value]) -> Value {
        self.built(class, module, arguments, 0)
    }

    fn built(&mut self, class: Arc<Class>, module: usize, arguments: &[Value], depth: usize) -> Value {
        let object = Object::Instance {
            class: class.clone(),
            module,
            fields: Vec::new(),
        };
        let this = self.heap.add(object);
        let Some(constructor) = class
            .methods
            .iter()
            .find(|method| method.name == "constructor")
            .cloned()
        else {
            return this;
        };
        let mut given = arguments.to_vec();
        for (at, param) in constructor.params.iter().enumerate() {
            if given.len() <= at {
                let found = self.injected(module, param, depth);
                given.push(found);
            }
            if let (true, Pattern::Name(name)) = (param.is_property, &param.pattern) {
                let found = given[at].clone();
                self.put(&this, name, found);
            }
        }
        let mut frame = self.frame_of(module);
        frame.this = Some(this.clone());
        let Value::Function(closure) = self.closure(constructor, &frame) else {
            return this;
        };
        self.invoke(&closure, &given, false);
        this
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
        match key.starts_with("table#") {
            true => self.named.get(key).cloned().unwrap_or_else(|| key.to_string()),
            false => key.to_string(),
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
        let library = model.library;
        let secrets: Vec<String> = model.secrets().iter().map(|column| column.name.clone()).collect();
        let mut plain = model.clone();
        plain.unwritten.clear();
        let all = Selection {
            added: secrets.clone(),
            ..Selection::default()
        };
        let row = self.fetch(&plain, &all, "", 0, 0);
        if let Value::Ref(id) = row
            && let Object::Row(row) = self.heap.get_mut(id)
        {
            row.flavour = Flavour::Plain;
        }
        let kept = match written {
            Value::Function(closure) => {
                let mut closure = (**closure).clone();
                closure.this = Some(Box::new(row.clone()));
                let arguments = match transform {
                    true => vec![Value::Unknown, row.clone()],
                    false => Vec::new(),
                };
                let returned = self.invoke(&closure, &arguments, false);
                match returned {
                    Value::Unknown | Value::Empty if transform => Some(row),
                    Value::Unknown | Value::Empty => None,
                    returned => Some(returned),
                }
            }
            _ => None,
        };
        let kept = kept.map_or_else(Vec::new, |value| self.exposed(&value, false));
        let gone = secrets
            .into_iter()
            .filter(|secret| !kept.iter().any(|one| one.column == *secret));
        let gone: Vec<String> = gone.collect();
        if let Some(model) = self.models.find_mut(library, &name) {
            model.unwritten.extend(gone);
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
