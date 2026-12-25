pub mod around;
pub mod callers;
pub mod helper;
pub mod miss;
pub mod sql;
pub mod table;
#[cfg(test)]
mod tests;

use crate::rust::rules::per_item::queries::{Library, behind_locals};
use crate::rust::rules::support::{View, arguments, declaration, receiver};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Statement {
    Lookup,
    Insert,
    Change,
}

impl Statement {
    pub fn advice(self) -> &'static str {
        match self {
            Statement::Lookup => {
                "one round trip per item: read the rows of all items with one query (`= any($1)`, `eq_any`, `IN (..)`) \
                 before the loop and look them up in a map."
            }
            Statement::Insert => {
                "one round trip per item: collect the rows and insert them with one statement (`unnest`, several \
                 `VALUES` rows, `.values(&rows)`)."
            }
            Statement::Change => {
                "one round trip per item: change all rows with one statement (`= any($1)`, `eq_any`, `IN (..)`)."
            }
        }
    }
}

pub fn statement(view: &View, call: u32, library: Library) -> Option<Statement> {
    let on = receiver(view, call)?;
    match library {
        Library::Sqlx => sql::shape(&sql::text(view, &behind_locals(view, on))?),
        Library::Postgres => sql::shape(&sql::written(view, *arguments(view, call).first()?)?),
        Library::Diesel => table::shape(view, call, on),
    }
}

pub fn text_differs_in(view: &View, scope: u32, call: u32, library: Library) -> bool {
    let given = match library {
        Library::Sqlx => receiver(view, call).and_then(|on| sql::given(view, &behind_locals(view, on))),
        Library::Postgres => arguments(view, call).first().copied(),
        Library::Diesel => None,
    };
    given.is_some_and(|given| sql::differs_in(view, scope, given))
}

pub fn inputs(view: &View, call: u32, library: Library) -> Vec<u32> {
    let mut nodes = receiver(view, call)
        .map(|on| behind_locals(view, on))
        .unwrap_or_default();
    if library == Library::Postgres {
        nodes = arguments(view, call).split_off(1);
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
