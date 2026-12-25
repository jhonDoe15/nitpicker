//! Rows that the database refuses the second time, because something in them can only exist once.
use crate::typescript::outlived_timeout::world::World;
use crate::typescript::outlived_timeout::world::at::At;
use crate::typescript::outlived_timeout::world::names::Value;
use oxc_ast::AstKind;

impl<'w> World<'w> {
    /// Whether a row sets a column to a value that is the same on each try.
    fn sets(&self, row: At<'w>, column: &str, call: At<'w>) -> bool {
        self.property(row, column).is_some_and(|value| {
            let is_new = self.held(value, call).is_some_and(|made| self.is_fresh(made));
            !is_new && value.name().is_none_or(|name| !name.is_mutated())
        })
    }

    /// A new row that names its own id.
    pub fn has_own_id(&self, row: At<'w>, call: At<'w>) -> bool {
        self.object(row).is_some_and(|row| ["id", "_id"].iter().any(|id| self.sets(row, id, call)))
    }

    /// Whether the values of a query are made anew for each try.
    pub fn brings_fresh(&self, call: At<'w>) -> bool {
        let names = call.all().filter(|at| at.is_name()).filter_map(|name| self.held(name, call));
        self.is_fresh(call) || names.into_iter().any(|made| self.is_fresh(made))
    }

    /// `db.insert(notes).values({ id, text })`, `db('notes').insert({ id, text })` and `from('notes').insert({ id })`.
    pub fn is_refused_twice(&self, call: At<'w>) -> bool {
        let values = call.up().up();
        if values.called() != "values" {
            return call.argument(0).is_some_and(|row| self.has_own_id(row, call));
        }
        let Some(row) = values.argument(0).and_then(|row| self.object(row)) else { return false };
        self.has_own_id(row, call) || call.argument(0).is_some_and(|table| self.repeats_unique(table, row, call))
    }

    /// Whether a row sets every column of a key or of a unique index that the schema of its table declares.
    fn repeats_unique(&self, table: At<'w>, row: At<'w>, call: At<'w>) -> bool {
        let Value::Code(made) = self.value(table) else { return false };
        let columns = made.argument(1).and_then(|columns| self.object(columns));
        let alone = columns.into_iter().flat_map(properties).any(|(name, column)| {
            let text = column.text();
            (text.contains(".unique(") || text.contains(".primaryKey(")) && self.sets(row, name, call)
        });
        let together = made.argument(2).into_iter().flat_map(At::all).any(|key| {
            let is_key = match key.called() {
                "on" => key.callee().is_some_and(|callee| callee.text().starts_with("unique")),
                name => name == "primaryKey",
            };
            let named = key.arguments().into_iter().flat_map(At::all).filter_map(At::member).map(|(_, name)| name);
            let mut named = named.peekable();
            is_key && named.peek().is_some() && named.all(|name| self.sets(row, name, call))
        });
        alone || together
    }
}

fn properties<'w>(object: At<'w>) -> Vec<(&'w str, At<'w>)> {
    let AstKind::ObjectExpression(it) = object.kind() else { return Vec::new() };
    let shown = it.properties.iter().filter_map(|property| {
        let property = object.to(property);
        let AstKind::ObjectProperty(it) = property.kind() else { return None };
        let name = property.to(&it.key).text().trim_matches(['\'', '"']);
        Some((name, property.to(&it.value)))
    });
    shown.collect()
}
