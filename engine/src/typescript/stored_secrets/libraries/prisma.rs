use super::{Selection, capitalized};
use crate::typescript::stored_secrets::eval::Machine;
use crate::typescript::stored_secrets::value::{Client, Library, Object, Value};

pub const OPERATIONS: &[&str] = &[
    "findUnique",
    "findUniqueOrThrow",
    "findFirst",
    "findFirstOrThrow",
    "findMany",
    "create",
    "createManyAndReturn",
    "update",
    "updateManyAndReturn",
    "upsert",
    "delete",
];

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
    fn selection(&self, options: &Value, omitted: &[String], depth: usize) -> Option<Selection> {
        let mut selection = Selection {
            omit: omitted.to_vec(),
            ..Selection::default()
        };
        if let Value::Flag(_) = options {
            return Some(selection);
        }
        let fields = self.entries(options)?;
        for (name, value) in &fields {
            match name.as_str() {
                "omit" => {
                    let (on, off) = self.switched(value)?;
                    selection.omit.retain(|column| !off.contains(column));
                    selection.omit.extend(on);
                }
                "select" | "include" if depth < 3 => {
                    let asked = self.entries(value)?;
                    let taken = asked.iter().filter(|(_, value)| !matches!(value, Value::Flag(false)));
                    for (column, value) in taken.clone() {
                        selection
                            .relations
                            .push((column.clone(), self.selection(value, &[], depth + 1)?));
                    }
                    if name == "select" {
                        selection.only = Some(taken.map(|(column, _)| column.clone()).collect());
                    }
                }
                _ => {}
            }
        }
        Some(selection)
    }

    /// `prisma.<model>.<operation>(options)`.
    pub fn prisma_query(
        &mut self,
        client: &Value,
        model: &str,
        operation: &str,
        options: &Value,
        at: (&str, usize),
    ) -> Value {
        let (query, module) = at;
        let omitted: Vec<String> = client
            .each()
            .into_iter()
            .filter_map(|one| match one {
                Value::Client(Client::Prisma(omit)) => Some(omit),
                _ => None,
            })
            .flatten()
            .filter(|(of, _)| of.eq_ignore_ascii_case(model))
            .map(|(_, column)| column)
            .collect();
        let options = match options {
            Value::Empty => Value::Flag(true),
            options => options.clone(),
        };
        let Some(selection) = self.selection(&options, &omitted, 0) else {
            return Value::Unknown;
        };
        let row = match self.models.find(Library::Prisma, model).cloned() {
            Some(found) => self.fetch(&found, &selection, query, module, 0),
            None => {
                let row = self.unknown_row(model, Library::Prisma, query, module);
                self.evidence(&row, &options, &selection);
                row
            }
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
            for name in takes {
                if crate::typescript::stored_secrets::names::may_be_secret(&name) {
                    row.add(&name);
                } else {
                    row.others.push(name);
                }
            }
            row.open &= selection.only.is_none();
            row.removed.clone_from(&selection.omit);
        }
    }

    /// `new PrismaClient({ omit })`.
    pub fn prisma_client(&mut self, options: &Value) -> Value {
        let mut omitted = Vec::new();
        let omit = self.entry(options, "omit");
        for (model, columns) in omit.and_then(|omit| self.entries(&omit)).unwrap_or_default() {
            let columns = self.entries(&columns).into_iter().flatten();
            omitted.extend(columns.map(|(column, _)| (capitalized(&model), column)));
        }
        Value::Client(Client::Prisma(omitted))
    }

    /// `prisma.$extends({ result: ... })` replaces the fields it names.
    pub fn prisma_extended(&mut self, client: &Value, extension: &Value) -> Value {
        let Value::Client(Client::Prisma(omitted)) = client else {
            return client.clone();
        };
        let mut omitted = omitted.clone();
        let result = self.entry(extension, "result");
        for (model, columns) in result.and_then(|result| self.entries(&result)).unwrap_or_default() {
            let columns = self.entries(&columns).into_iter().flatten();
            omitted.extend(columns.map(|(column, _)| (capitalized(&model), column)));
        }
        Value::Client(Client::Prisma(omitted))
    }
}
