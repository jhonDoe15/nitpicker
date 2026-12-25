pub mod around;
pub mod callers;
pub mod helper;
pub mod miss;
mod statements;
#[cfg(test)]
mod tests;

pub use statements::{sql, table};

use crate::rust::rules::per_item::queries::{Library, behind_locals};
use crate::rust::rules::support::{View, arguments, declaration, receiver};
use statements::{keys, orm};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Statement {
    Lookup,
    Insert,
    Change,
}

impl Statement {
    pub fn advice(self, library: Library) -> &'static str {
        match (self, library) {
            (Statement::Lookup, Library::Redis) => {
                "one round trip per item: read all keys with one `mget` before the loop."
            }
            (Statement::Insert, Library::Redis) => {
                "one round trip per item: write all keys with one `mset` or one `pipe()`."
            }
            (Statement::Change, Library::Redis) => "one round trip per item: `del` takes the list of all keys.",
            (Statement::Lookup, Library::SeaOrm) => {
                "one round trip per item: read the rows of all items with one query (`is_in(..)`, or `load_one` and \
                 `load_many` for related rows) before the loop and look them up in a map."
            }
            (Statement::Insert, Library::SeaOrm) => {
                "one round trip per item: collect the rows and insert them with one `insert_many(..)`."
            }
            (Statement::Change, Library::SeaOrm) => {
                "one round trip per item: change all rows with one statement (`delete_many()` with `is_in(..)`)."
            }
            (Statement::Lookup, _) => {
                "one round trip per item: read the rows of all items with one query (`= any($1)`, `eq_any`, `IN (..)`) \
                 before the loop and look them up in a map."
            }
            (Statement::Insert, _) => {
                "one round trip per item: collect the rows and insert them with one statement (`unnest`, several \
                 `VALUES` rows, `.values(&rows)`)."
            }
            (Statement::Change, _) => {
                "one round trip per item: change all rows with one statement (`= any($1)`, `eq_any`, `IN (..)`)."
            }
        }
    }
}

pub fn plain(view: &View, call: u32, library: Library) -> Option<String> {
    let written = match library {
        Library::Sqlx => sql::text(view, &behind_locals(view, receiver(view, call)?)),
        Library::Postgres => sql::written(view, *arguments(view, call).first()?),
        Library::Diesel => table::plain(view, call),
        Library::SeaOrm => orm::plain(view, call),
        Library::Redis => keys::plain(view, call),
    };
    written.map(|written| sql::plain(&written))
}

pub fn statement(view: &View, call: u32, library: Library) -> Option<Statement> {
    let on = receiver(view, call)?;
    match library {
        Library::Sqlx => sql::shape(&sql::text(view, &behind_locals(view, on))?),
        Library::Postgres => sql::shape(&sql::written(view, *arguments(view, call).first()?)?),
        Library::Diesel => table::shape(view, call, on),
        Library::SeaOrm => orm::shape(view, call),
        Library::Redis => keys::shape(view, call),
    }
}

pub fn text_differs_in(view: &View, scope: u32, call: u32, library: Library) -> bool {
    let given = match library {
        Library::Sqlx => receiver(view, call).and_then(|on| sql::given(view, &behind_locals(view, on))),
        Library::Postgres => arguments(view, call).first().copied(),
        Library::Diesel | Library::SeaOrm | Library::Redis => None,
    };
    given.is_some_and(|given| sql::differs_in(view, scope, given))
}

pub fn inputs(view: &View, call: u32, library: Library) -> Vec<u32> {
    let mut nodes = receiver(view, call)
        .map(|on| behind_locals(view, on))
        .unwrap_or_default();
    if library == Library::Postgres {
        nodes = arguments(view, call).split_off(1);
    } else if library == Library::Redis {
        nodes = arguments(view, call);
    }
    let read = nodes.into_iter().flat_map(|node| view.below(node));
    read.filter(|inner| view.kind(*inner) == "identifier").collect()
}

pub fn within(view: &View, outer: u32, inner: u32) -> bool {
    let (outer, inner) = (&view.nodes[outer as usize], &view.nodes[inner as usize]);
    outer.start <= inner.start && inner.end <= outer.end
}

pub fn varies(view: &View, around: u32, node: u32) -> bool {
    view.below(node)
        .filter(|inner| view.kind(*inner) == "identifier")
        .any(|name| declaration(view, name, view.text(name)).is_some_and(|held| within(view, around, held)))
}

pub fn depends_on_item(view: &View, around: u32, call: u32, library: Library) -> bool {
    inputs(view, call, library)
        .into_iter()
        .any(|name| varies(view, around, name))
}
