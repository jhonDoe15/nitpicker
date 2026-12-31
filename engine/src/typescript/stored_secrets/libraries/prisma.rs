//! The queries of Prisma.
use crate::typescript::stored_secrets::eval::Machine;
use crate::typescript::stored_secrets::state::query::{Selection, Site};
use crate::typescript::stored_secrets::value::{Client, Library, Object, Value};
use crate::wording::capitalized;

/// The columns that the client leaves out of every query of a model.
fn client_omits(client: &Value, model: &str) -> Vec<String> {
    client
        .each()
        .into_iter()
        .filter_map(|one| match one {
            Value::Client(Client::Prisma(omit)) => Some(omit),
            _ => None,
        })
        .flatten()
        .filter(|(of, _)| of.eq_ignore_ascii_case(model))
        .map(|(_, column)| column)
        .collect()
}

impl Machine<'_> {
    /// The names a query sets to `true`.
    fn switched(&self, value: &Value) -> Option<(Vec<String>, Vec<String>)> {
        let fields = self.entries(value)?;
        let (mut on, mut off) = (Vec::new(), Vec::new());
        for (name, value) in fields {
            match value {
                Value::Flag(false) => off.push(name),
                _ => on.push(name),
            }
        }
        Some((on, off))
    }

    /// What `select`, `include` and `omit` ask for; `None` when they cannot be read.
    fn prisma_selection(&self, options: &Value, omitted: &[String], depth: usize) -> Option<Selection> {
        let mut selection = Selection {
            omit: omitted.to_vec(),
            ..Selection::default()
        };
        if let Value::Flag(_) = options {
            return Some(selection);
        }
        for (name, value) in &self.entries(options)? {
            match name.as_str() {
                "omit" => self.omit_part(&mut selection, value)?,
                "select" | "include" if depth < 3 => self.taken_part(&mut selection, (name, value), depth)?,
                _ => {}
            }
        }
        Some(selection)
    }

    fn omit_part(&self, selection: &mut Selection, value: &Value) -> Option<()> {
        let (on, off) = self.switched(value)?;
        selection.omit.retain(|column| !off.contains(column));
        selection.omit.extend(on);
        Some(())
    }

    fn taken_part(&self, selection: &mut Selection, (name, value): (&str, &Value), depth: usize) -> Option<()> {
        let asked = self.entries(value)?;
        let taken = asked.iter().filter(|(_, value)| !matches!(value, Value::Flag(false)));
        for (column, value) in taken.clone() {
            let inner = self.prisma_selection(value, &[], depth + 1)?;
            selection.relations.push((column.clone(), inner));
        }
        if name == "select" {
            selection.only = Some(taken.map(|(column, _)| column.clone()).collect());
        }
        Some(())
    }

    /// `prisma.<model>.<operation>(options)`.
    pub fn prisma_query(
        &mut self,
        (client, model, operation): (&Value, &str, &str),
        options: &Value,
        site: &Site,
    ) -> Value {
        let omitted = client_omits(client, model);
        let options = match options {
            Value::Empty => Value::Flag(true),
            options => options.clone(),
        };
        let Some(selection) = self.prisma_selection(&options, &omitted, 0) else {
            return Value::Unknown;
        };
        let row = if let Some(found) = self.models.find(Library::Prisma, model).cloned() {
            self.fetch(&found, &selection, site)
        } else {
            let row = self.unknown_row(model, Library::Prisma, site);
            self.evidence(&row, &options, &selection);
            row
        };
        match operation {
            "findMany" | "createManyAndReturn" | "updateManyAndReturn" => self.heap.list(row),
            _ => row,
        }
    }

    /// The columns that a query names when no schema does.
    fn evidence(&mut self, row: &Value, options: &Value, selection: &Selection) {
        let mut names: Vec<String> = selection.only.clone().unwrap_or_default();
        if let Some(data) = self.entry(options, "data") {
            names.extend(self.entries(&data).into_iter().flatten().map(|(name, _)| name));
        }
        let Value::Ref(id) = row else {
            return;
        };
        let takes: Vec<String> = names.into_iter().filter(|name| selection.takes(name, false)).collect();
        if let Object::Row(row) = self.heap.get_mut(*id) {
            row.name_columns(takes);
            row.open &= selection.only.is_none();
            row.removed.clone_from(&selection.omit);
        }
    }

    /// The columns that `{ user: { password: true } }` names, by model.
    fn omitted_columns(&self, models: Option<Value>) -> Vec<(String, String)> {
        let mut omitted = Vec::new();
        for (model, columns) in models.and_then(|models| self.entries(&models)).unwrap_or_default() {
            let columns = self.entries(&columns).into_iter().flatten();
            omitted.extend(columns.map(|(column, _)| (capitalized(&model), column)));
        }
        omitted
    }

    /// `new PrismaClient({ omit })`.
    pub fn prisma_client(&mut self, options: &Value) -> Value {
        Value::Client(Client::Prisma(self.omitted_columns(self.entry(options, "omit"))))
    }

    /// `prisma.$extends({ result: ... })` replaces the fields it names.
    pub fn prisma_extended(&mut self, client: &Value, extension: &Value) -> Value {
        let Value::Client(Client::Prisma(omitted)) = client else {
            return client.clone();
        };
        let mut omitted = omitted.clone();
        omitted.extend(self.omitted_columns(self.entry(extension, "result")));
        Value::Client(Client::Prisma(omitted))
    }
}
