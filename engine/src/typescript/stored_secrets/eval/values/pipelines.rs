//! What an aggregation pipeline of Mongoose returns.
use crate::typescript::stored_secrets::eval::Machine;
use crate::typescript::stored_secrets::models::Model;
use crate::typescript::stored_secrets::state::query::{Selection, Site};
use crate::typescript::stored_secrets::value::{Object, Value};

fn off(value: &Value) -> bool {
    matches!(value, Value::Flag(false) | Value::Empty)
}

/// A pipeline while its stages are read.
struct Pipeline<'a> {
    model: &'a Model,
    site: &'a Site,
    base: Value,
    joined: Vec<(String, Value)>,
}

impl Machine<'_> {
    /// What the `$project` and `$unset` stages of a pipeline keep out of a row.
    fn staged(&mut self, row: &Value, model: &Model, stage: &Value) {
        if let Some(named) = self.entry(stage, "$unset") {
            for name in self.texts(&named) {
                self.drop_column(row, &name);
            }
        }
        let Some(projection) = self.entry(stage, "$project") else {
            return;
        };
        let kept = self.entries(&projection).unwrap_or_default();
        let excluding = kept.iter().all(|(_, value)| off(value));
        for column in model.secrets() {
            let named = kept.iter().find(|(name, _)| *name == column.name);
            if named.map_or(!excluding, |(_, value)| off(value)) {
                self.drop_column(row, &column.name);
            }
        }
    }

    fn lookup_text(&self, lookup: &Value, key: &str) -> String {
        let found = self.entry(lookup, key);
        found.map_or_else(String::new, |value| self.texts(&value).concat())
    }

    fn joined(&mut self, lookup: &Value, site: &Site) -> Option<(String, Value)> {
        let (from, field) = (self.lookup_text(lookup, "from"), self.lookup_text(lookup, "as"));
        let found = self.models.all().iter().find(|model| {
            let name = model.name.to_lowercase();
            from == name || from == format!("{name}s")
        });
        let found = found.cloned()?;
        let row = self.fetch_at(&found, &Selection::default(), (site, 1));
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
        site: &Site,
    ) -> Value {
        let base = self.fetch(model, &Selection::default(), site);
        let Some(stages) = stages.and_then(|stages| self.stages(stages)) else {
            return Value::Unknown;
        };
        let mut pipeline = Pipeline {
            model,
            site,
            base,
            joined: Vec::new(),
        };
        for stage in &stages {
            let reshaped = ["$group", "$replaceRoot", "$replaceWith", "$count"];
            if reshaped.iter().any(|one| self.entry(stage, one).is_some()) {
                return Value::Unknown;
            }
            self.stage(&mut pipeline, stage);
        }
        if let Value::Ref(id) = pipeline.base
            && let Object::Row(row) = self.heap.get_mut(id)
        {
            row.fields.extend(pipeline.joined);
        }
        self.heap.list(pipeline.base)
    }

    fn stage(&mut self, pipeline: &mut Pipeline, stage: &Value) {
        if let Some(lookup) = self.entry(stage, "$lookup") {
            pipeline.joined.extend(self.joined(&lookup, pipeline.site));
        }
        self.staged(&pipeline.base, pipeline.model, stage);
        let Some(projection) = self.entry(stage, "$project") else {
            return;
        };
        let kept = self.entries(&projection).unwrap_or_default();
        if !kept.iter().all(|(_, value)| off(value)) {
            pipeline
                .joined
                .retain(|(field, _)| kept.iter().any(|(name, _)| name == field));
        }
    }
}
