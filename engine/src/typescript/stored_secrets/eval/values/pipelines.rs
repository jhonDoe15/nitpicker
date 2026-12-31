//! What an aggregation pipeline of Mongoose returns.
use crate::typescript::stored_secrets::eval::Machine;
use crate::typescript::stored_secrets::libraries::Selection;
use crate::typescript::stored_secrets::models::Model;
use crate::typescript::stored_secrets::value::{Object, Value};

impl Machine<'_> {
    /// What the `$project` and `$unset` stages of a pipeline keep out of a row.
    fn staged(&mut self, row: &Value, model: &Model, stage: &Value) {
        if let Some(named) = self.entry(stage, "$unset") {
            let named = self.texts(&named);
            named.iter().for_each(|name| self.drop_column(row, name));
        }
        let Some(projection) = self.entry(stage, "$project") else {
            return;
        };
        let kept = self.entries(&projection).unwrap_or_default();
        let off = |value: &Value| matches!(value, Value::Flag(false) | Value::Empty);
        let excluding = kept.iter().all(|(_, value)| off(value));
        for column in model.secrets() {
            let named = kept.iter().find(|(name, _)| *name == column.name);
            if named.map_or(!excluding, |(_, value)| off(value)) {
                self.drop_column(row, &column.name);
            }
        }
    }

    fn joined(&mut self, lookup: &Value, query: &str, module: usize) -> Option<(String, Value)> {
        let text = |machine: &Self, key: &str| {
            let found = machine.entry(lookup, key);
            found.map(|value| machine.texts(&value).concat()).unwrap_or_default()
        };
        let (from, field) = (text(self, "from"), text(self, "as"));
        let found = self.models.all().iter().find(|model| {
            let name = model.name.to_lowercase();
            from == name || from == format!("{name}s")
        });
        let found = found.cloned()?;
        let row = self.fetch(&found, &Selection::default(), query, module, 1);
        if let Some(pipeline) = self.entry(lookup, "pipeline") {
            for stage in self.stages(&pipeline).unwrap_or_default() {
                self.staged(&row, &found, &stage);
            }
        }
        Some((field, row))
    }

    fn stages(&self, pipeline: &Value) -> Option<Vec<Value>> {
        let Value::Ref(id) = pipeline else {
            return None;
        };
        match self.heap.get(*id) {
            Object::Tuple(stages) => Some(stages.clone()),
            _ => None,
        }
    }

    pub(in crate::typescript::stored_secrets) fn aggregated(
        &mut self,
        model: &Model,
        stages: Option<&Value>,
        query: &str,
        module: usize,
    ) -> Value {
        let base = self.fetch(model, &Selection::default(), query, module, 0);
        let Some(stages) = stages.and_then(|stages| self.stages(stages)) else {
            return Value::Unknown;
        };
        let mut joined = Vec::new();
        for stage in &stages {
            let reshaped = ["$group", "$replaceRoot", "$replaceWith", "$count"];
            if reshaped.iter().any(|one| self.entry(stage, one).is_some()) {
                return Value::Unknown;
            }
            if let Some(lookup) = self.entry(stage, "$lookup") {
                joined.extend(self.joined(&lookup, query, module));
            }
            self.staged(&base, model, stage);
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
}
