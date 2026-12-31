//! The repositories of TypeORM and the models of Sequelize.
use super::Selection;
use crate::typescript::stored_secrets::eval::{Frame, Machine};
use crate::typescript::stored_secrets::models::{Model, mongoose};
use crate::typescript::stored_secrets::value::{Client, Library, Value};

impl Machine<'_> {
    /// The names of `['id', 'email']` or of `{ id: true, owner: true }`.
    fn chosen(&self, value: &Value) -> Option<Vec<String>> {
        match self.entries(value) {
            Some(fields) => {
                let taken = fields
                    .into_iter()
                    .filter(|(_, value)| !matches!(value, Value::Flag(false)));
                Some(taken.map(|(name, _)| name).collect())
            }
            None => Some(self.texts(value)).filter(|texts| !texts.is_empty()),
        }
    }

    fn typeorm_selection(&self, options: Option<&Value>) -> Option<Selection> {
        let mut selection = Selection::default();
        let Some(options) = options else {
            return Some(selection);
        };
        if let Some(select) = self.entry(options, "select") {
            selection.only = Some(self.chosen(&select)?);
        }
        if let Some(relations) = self.entry(options, "relations") {
            let names = self.chosen(&relations)?;
            selection.relations = names.into_iter().map(|name| (name, Selection::default())).collect();
        }
        Some(selection)
    }

    pub fn orm_repository(
        &mut self,
        frame: &mut Frame,
        client: &Client,
        name: &str,
        arguments: &[Value],
        query: &str,
    ) -> Option<Value> {
        let Client::Repository(of) = client else {
            return None;
        };
        let model = self.models.find(Library::TypeOrm, of)?.clone();
        let first = arguments.first();
        match name {
            "find" | "findBy" | "findOne" | "findOneBy" | "findOneOrFail" | "findOneByOrFail" | "findAndCount"
            | "findAndCountBy" => {
                let options = first.filter(|_| !name.ends_with("By") && !name.ends_with("ByOrFail"));
                let Some(selection) = self.typeorm_selection(options) else {
                    return Some(Value::Unknown);
                };
                let row = self.fetch(&model, &selection, query, frame.module, 0);
                Some(match name {
                    "find" | "findBy" => self.heap.list(row),
                    "findAndCount" | "findAndCountBy" => {
                        let rows = self.heap.list(row);
                        let pair = vec![rows, Value::Unknown];
                        self.heap
                            .add(crate::typescript::stored_secrets::value::Object::Tuple(pair))
                    }
                    _ => row,
                })
            }
            "save" => Some(first.cloned().unwrap_or(Value::Unknown)),
            "create" | "merge" => Some(self.created(&model, query, frame.module)),
            "preload" => Some(self.fetch(&model, &Selection::default(), query, frame.module, 0)),
            "createQueryBuilder" => {
                let row = self.fetch(&model, &Selection::default(), query, frame.module, 0);
                Some(self.heap.list(row))
            }
            _ => Some(Value::Unknown),
        }
    }

    /// `schema.post('save', hook)` of Mongoose.
    pub fn saved_hook(&mut self, key: &str, arguments: &[Value]) {
        let [Value::Text(event), Value::Function(hook)] = arguments else {
            return;
        };
        let fields = mongoose::blanked(&hook.function);
        if let ("save", Some(model)) = (&**event, self.models.find_mut(Library::Mongoose, key)) {
            model.blanked.extend(fields);
        }
    }

    /// A new object of the model, which has the hidden columns too.
    pub fn created(&mut self, model: &Model, query: &str, module: usize) -> Value {
        let hidden = model.columns.iter().filter(|column| column.hidden);
        let selection = Selection {
            added: hidden.map(|column| column.name.clone()).collect(),
            ..Selection::default()
        };
        let row = self.fetch(model, &selection, query, module, 0);
        model.blanked.iter().for_each(|column| self.drop_column(&row, column));
        row
    }

    fn sequelize_selection(&self, options: Option<&Value>) -> Option<Selection> {
        let mut selection = Selection::default();
        let Some(attributes) = options.and_then(|options| self.entry(options, "attributes")) else {
            return Some(selection);
        };
        match self.entry(&attributes, "exclude") {
            Some(exclude) => selection.omit = self.texts(&exclude),
            None => selection.only = Some(self.chosen(&attributes)?),
        }
        Some(selection)
    }

    /// `User.findByPk(id)` of Sequelize.
    pub fn orm_static(
        &mut self,
        frame: &mut Frame,
        model: &str,
        name: &str,
        arguments: &[Value],
        query: &str,
    ) -> Option<Value> {
        let model = self.models.find(Library::Sequelize, model)?.clone();
        let options = match name {
            "findByPk" => arguments.get(1),
            _ => arguments.first(),
        };
        match name {
            "findByPk" | "findOne" | "findAll" | "findAndCountAll" => {
                let Some(selection) = self.sequelize_selection(options) else {
                    return Some(Value::Unknown);
                };
                let row = self.fetch(&model, &selection, query, frame.module, 0);
                Some(match name {
                    "findAll" => self.heap.list(row),
                    "findAndCountAll" => {
                        let rows = self.heap.list(row);
                        self.heap.record(vec![("rows".to_string(), rows)])
                    }
                    _ => row,
                })
            }
            "create" | "build" => Some(self.created(&model, query, frame.module)),
            _ => Some(Value::Unknown),
        }
    }
}
