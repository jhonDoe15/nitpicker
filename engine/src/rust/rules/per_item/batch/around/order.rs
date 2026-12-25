use crate::rust::rules::per_item::batch::{sql, table, within};
use crate::rust::rules::per_item::queries::{Library, behind_locals, library};
use crate::rust::rules::support::{View, arguments, calls, declaration, receiver};

const LOCKS: &[&str] = &[
    " for update",
    " for no key update",
    " for share",
    " for key share",
    "pg_advisory",
];

pub fn plain(view: &View, call: u32) -> Option<String> {
    let written = match library(view, call)? {
        Library::Sqlx => sql::text(view, &behind_locals(view, receiver(view, call)?)),
        Library::Postgres => sql::written(view, *arguments(view, call).first()?),
        Library::Diesel => table::plain(view, call),
    };
    written.map(|written| sql::plain(&written))
}

fn statements(view: &View, around: u32) -> Vec<String> {
    calls(view, around)
        .into_iter()
        .filter_map(|call| plain(view, call))
        .collect()
}

pub fn locks_rows(view: &View, around: u32) -> bool {
    statements(view, around)
        .iter()
        .any(|sql| LOCKS.iter().any(|lock| sql.contains(lock)))
}

pub fn adds_to_what_it_reads(view: &View, around: u32, call: u32) -> bool {
    let added = plain(view, call).filter(|sql| sql.starts_with("insert into "));
    let added = added.and_then(|sql| sql::table(&sql).map(str::to_string));
    added.is_some_and(|table| read_tables(view, around).contains(&table))
}

pub fn changes_twice(view: &View, around: u32, call: u32) -> bool {
    let Some(own) = plain(view, call).filter(|sql| !sql.starts_with("select ")) else {
        return false;
    };
    let inserts = own.starts_with("insert into ");
    let changes = |sql: &String| match inserts {
        true => sql.starts_with("insert into "),
        false => sql.starts_with("update ") || sql.starts_with("delete from "),
    };
    let others = statements(view, around).into_iter().filter(changes);
    others.filter(|other| sql::table(other) == sql::table(&own)).count() > 1
}

fn fetches(view: &View, node: u32) -> bool {
    view.below(node).any(|inner| view.kind(inner) == "await_expression")
        || calls(view, node).into_iter().any(|call| library(view, call).is_some())
}

fn fetched(view: &View, around: u32, value: u32) -> bool {
    let names = view.below(value).filter(|inner| view.kind(*inner) == "identifier");
    let held = names.filter_map(|name| declaration(view, name, view.text(name)));
    let mut inside = held
        .filter(|held| within(view, around, *held))
        .filter_map(|held| view.field(held, "value"));
    fetches(view, value) || inside.any(|value| fetches(view, value))
}

pub fn feeds_the_next_pass(view: &View, around: u32, inputs: &[u32]) -> bool {
    let kept = |name: &u32| declaration(view, *name, view.text(*name)).is_some_and(|held| !within(view, around, held));
    let kept: Vec<&str> = inputs
        .iter()
        .filter(|name| kept(name))
        .map(|name| view.text(*name))
        .collect();
    let mut assigned = view
        .below(around)
        .filter(|node| view.kind(*node) == "assignment_expression");
    !kept.is_empty()
        && assigned.any(|node| {
            let target = view
                .field(node, "left")
                .is_some_and(|left| kept.contains(&view.text(left)));
            target
                && view
                    .field(node, "right")
                    .is_some_and(|value| fetched(view, around, value))
        })
}

pub fn inserted_tables(view: &View, around: u32) -> Vec<String> {
    let inserts = statements(view, around)
        .into_iter()
        .filter(|sql| sql.starts_with("insert into "));
    inserts.filter_map(|sql| sql::table(&sql).map(str::to_string)).collect()
}

pub fn written_tables(view: &View, around: u32) -> Vec<String> {
    let writes = statements(view, around)
        .into_iter()
        .filter(|sql| !sql.starts_with("select "));
    writes.filter_map(|sql| sql::table(&sql).map(str::to_string)).collect()
}

pub fn read_tables(view: &View, around: u32) -> Vec<String> {
    let reads = statements(view, around)
        .into_iter()
        .filter(|sql| sql.starts_with("select "));
    reads.filter_map(|sql| sql::table(&sql).map(str::to_string)).collect()
}

pub fn written_table(view: &View, call: u32) -> Option<String> {
    let write = plain(view, call).filter(|sql| !sql.starts_with("select "))?;
    sql::table(&write).map(str::to_string)
}

pub fn read_table(view: &View, call: u32) -> Option<String> {
    let read = plain(view, call).filter(|sql| sql.starts_with("select "))?;
    sql::table(&read).map(str::to_string)
}

pub fn takes_locks(view: &View, function: u32) -> bool {
    let written = sql::plain(view.text(function));
    LOCKS.iter().any(|lock| written.contains(lock))
}

pub fn reads_what_it_writes(view: &View, around: u32, call: u32) -> bool {
    read_table(view, call).is_some_and(|table| written_tables(view, around).contains(&table))
}
