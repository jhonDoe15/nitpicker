//! Mongoose queries, and the methods that the rows and lists of any library have.
use super::Selection;
use crate::typescript::stored_secrets::eval::{Frame, Machine};
use crate::typescript::stored_secrets::models::Model;
use crate::typescript::stored_secrets::value::{Flavour, Library, Object, Value};

/// What `'-password name +email'` or `{ password: 0 }` asks for.
pub fn selection(text: &str, selection: &mut Selection) {
    let mut only = Vec::new();
    for word in text.split_whitespace() {
        if let Some(name) = word.strip_prefix('-') {
            selection.omit.push(name.to_string());
        } else if let Some(name) = word.strip_prefix('+') {
            selection.added.push(name.to_string());
        } else {
            only.push(word.to_string());
        }
    }
    if !only.is_empty() {
        selection.only = Some(only);
    }
}

impl Machine<'_> {
    fn projection(&self, value: &Value) -> Selection {
        let mut found = Selection::default();
        match value {
            Value::Text(text) => selection(text, &mut found),
            value if !self.texts(value).is_empty() => selection(&self.texts(value).join(" "), &mut found),
            value => {
                for (name, value) in self.entries(value).unwrap_or_default() {
                    let off = matches!(value, Value::Flag(false)) || matches!(&value, Value::Empty);
                    if off {
                        found.omit.push(name)
                    } else {
                        found.added.push(name)
                    }
                }
            }
        }
        found
    }

    fn documents(&mut self, model: &Model, options: &Selection, many: bool, query: &str, module: usize) -> Value {
        let row = self.fetch(model, options, query, module, 0);
        if many { self.heap.list(row) } else { row }
    }

    /// `User.findById(id)` and the like.
    pub fn mongoose_static(
        &mut self,
        frame: &mut Frame,
        model: &str,
        name: &str,
        arguments: &[Value],
        query: &str,
    ) -> Option<Value> {
        let name_of = self.named.get(model).cloned().unwrap_or_else(|| model.to_string());
        let model = self.models.find(Library::Mongoose, &name_of)?.clone();
        let projected = |machine: &Self, at: usize| {
            arguments
                .get(at)
                .map_or_else(Selection::default, |value| machine.projection(value))
        };
        let options = |machine: &Self| {
            let projection = arguments
                .get(2)
                .and_then(|options| machine.entry(options, "projection"));
            projection.map_or_else(Selection::default, |value| machine.projection(&value))
        };
        let (selection, many) = match name {
            "find" => (projected(self, 1), true),
            "findOne" | "findById" => (projected(self, 1), false),
            "findByIdAndUpdate" | "findOneAndUpdate" | "findByIdAndDelete" | "findOneAndDelete" => {
                (options(self), false)
            }
            "create" => return Some(self.created(&model, query, frame.module)),
            "aggregate" => return Some(self.aggregated(&model, arguments.first(), query, frame.module)),
            "countDocuments" | "exists" | "updateOne" | "updateMany" | "deleteOne" | "deleteMany" | "count" => {
                return Some(Value::Unknown);
            }
            _ => return None,
        };
        Some(self.documents(&model, &selection, many, query, frame.module))
    }

    /// `aggregate([{ $lookup }, { $project }])`: the rows that are joined in.
    fn aggregated(&mut self, model: &Model, stages: Option<&Value>, query: &str, module: usize) -> Value {
        let base = self.fetch(model, &Selection::default(), query, module, 0);
        let Some(Value::Ref(id)) = stages else {
            return Value::Unknown;
        };
        let Object::Tuple(stages) = self.heap.get(*id).clone() else {
            return Value::Unknown;
        };
        let mut joined = Vec::new();
        for stage in &stages {
            if let Some(lookup) = self.entry(stage, "$lookup") {
                let from = self
                    .entry(&lookup, "from")
                    .map(|from| self.texts(&from).concat())
                    .unwrap_or_default();
                let field = self
                    .entry(&lookup, "as")
                    .map(|field| self.texts(&field).concat())
                    .unwrap_or_default();
                let found = self.models.all().iter().find(|model| {
                    let name = model.name.to_lowercase();
                    from == name || from == format!("{name}s")
                });
                let Some(found) = found.cloned() else {
                    continue;
                };
                let row = self.fetch(&found, &Selection::default(), query, module, 1);
                joined.push((field, row));
            }
            if let Some(projection) = self.entry(stage, "$project") {
                let kept = self.entries(&projection).unwrap_or_default();
                let excluding = kept.iter().all(|(_, value)| matches!(value, Value::Flag(false)));
                if !excluding {
                    joined.retain(|(field, _)| kept.iter().any(|(name, _)| name == field));
                }
            }
        }
        if let Value::Ref(id) = base
            && let Object::Row(row) = self.heap.get_mut(id)
        {
            row.fields.extend(joined);
        }
        self.heap.list(base)
    }

    /// The rows a value holds, through lists.
    pub fn held_rows(&self, value: &Value, depth: usize) -> Vec<usize> {
        let mut found = Vec::new();
        for one in value.each() {
            let Value::Ref(id) = one else {
                continue;
            };
            match self.heap.get(id) {
                Object::Row(_) => found.push(id),
                Object::List(items) if depth < 4 => found.extend(self.held_rows(items, depth + 1)),
                Object::Tuple(items) if depth < 4 => {
                    items
                        .iter()
                        .for_each(|item| found.extend(self.held_rows(item, depth + 1)));
                }
                _ => {}
            }
        }
        found
    }

    fn change_rows(&mut self, value: &Value, change: impl Fn(&mut crate::typescript::stored_secrets::value::Row)) {
        for id in self.held_rows(value, 0) {
            if let Object::Row(row) = self.heap.get_mut(id) {
                change(row);
            }
        }
    }

    fn populate(&mut self, frame: &Frame, value: &Value, arguments: &[Value]) {
        let Some(first) = arguments.first() else {
            return;
        };
        let (path, mut options) = match first {
            Value::Text(path) => (path.to_string(), Selection::default()),
            other => {
                let path = self
                    .entry(other, "path")
                    .map(|path| self.texts(&path).concat())
                    .unwrap_or_default();
                let select = self.entry(other, "select").map(|select| self.projection(&select));
                (path, select.unwrap_or_default())
            }
        };
        if let Some(select) = arguments.get(1) {
            options = self.projection(select);
        }
        for id in self.held_rows(value, 0) {
            let Object::Row(row) = self.heap.get(id).clone() else {
                continue;
            };
            let model = self.models.find(row.library, &row.model);
            let relation = model.and_then(|model| model.relation(&path)).cloned();
            let Some(relation) = relation else {
                continue;
            };
            let Some(target) = self.models.find(row.library, &relation.target).cloned() else {
                continue;
            };
            let query = row.query.as_ref().map_or_else(String::new, |(query, _)| query.clone());
            let found = self.fetch(&target, &options, &query, frame.module, 1);
            let found = if relation.many { self.heap.list(found) } else { found };
            if let Object::Row(row) = self.heap.get_mut(id) {
                row.fields.retain(|(name, _)| *name != path);
                row.fields.push((path.clone(), found));
            }
        }
    }

    /// The methods of a query result: of a Mongoose query, a document, or a list.
    pub fn result_method(
        &mut self,
        frame: &mut Frame,
        value: &Value,
        name: &str,
        arguments: &[Value],
    ) -> Option<Value> {
        let rows = self.held_rows(value, 0);
        let is_row = !rows.is_empty();
        match name {
            "select" if is_row && matches!(arguments.first(), Some(Value::Unknown | Value::Union(_))) => {
                Some(Value::Unknown)
            }
            "select" if is_row => {
                let mut options = arguments
                    .first()
                    .map_or_else(Selection::default, |value| self.projection(value));
                if let Some(list @ Value::Ref(_)) = arguments.first() {
                    let columns = self.texts(list);
                    let columns = columns
                        .iter()
                        .map(|one| one.rsplit('.').next().unwrap_or(one).to_string());
                    options.only = Some(columns.collect());
                }
                self.select_again(value, &options);
                Some(value.clone())
            }
            "lean" if is_row => {
                self.change_rows(value, |row| row.flavour = Flavour::Plain);
                Some(value.clone())
            }
            "populate" if is_row => {
                self.populate(frame, value, arguments);
                Some(value.clone())
            }
            "sort" | "skip" | "limit" | "exec" | "session" | "orFail" | "collation" | "read" | "where" | "hint"
            | "orderBy" | "leftJoin" | "andWhere" | "orWhere" | "take" | "addOrderBy" | "reverse" | "slice"
            | "concat" | "flat" | "toSorted" | "toReversed" | "as" => Some(value.clone()),
            "getOne" | "getOneOrFail" => Some(self.item(value)),
            "getMany" => Some(value.clone()),
            "getManyAndCount" => {
                let pair = vec![value.clone(), Value::Unknown];
                Some(self.heap.add(Object::Tuple(pair)))
            }
            "toObject" | "get" if is_row => Some(self.copy(value, false, 0)),
            "toJSON" if is_row => Some(self.copy(value, true, 0)),
            "save" | "reload" => Some(value.clone()),
            "set" | "setDataValue" if is_row => {
                if let [Value::Text(column), new, ..] = arguments {
                    let (column, new) = (column.to_string(), new.clone());
                    self.put(value, &column, new);
                }
                Some(value.clone())
            }
            _ => None,
        }
    }

    /// `.select()` after the query: leaves columns out, or asks for hidden ones.
    fn select_again(&mut self, value: &Value, options: &Selection) {
        for id in self.held_rows(value, 0) {
            let Object::Row(row) = self.heap.get(id).clone() else {
                continue;
            };
            let hidden: Vec<String> = self
                .models
                .find(Library::Mongoose, &row.model)
                .map(|model| {
                    let hidden = model.secrets().into_iter().filter(|column| column.hidden);
                    hidden.map(|column| column.name.clone()).collect()
                })
                .unwrap_or_default();
            if let Object::Row(row) = self.heap.get_mut(id) {
                for name in &options.added {
                    if hidden.contains(name) {
                        row.add(name);
                    }
                }
                options.omit.iter().for_each(|name| row.remove(name));
                if let Some(only) = &options.only {
                    let gone: Vec<String> = row
                        .secrets
                        .iter()
                        .filter(|name| !only.contains(name))
                        .cloned()
                        .collect();
                    gone.iter().for_each(|name| row.remove(name));
                }
            }
        }
    }
}
