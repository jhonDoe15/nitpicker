//! `no-unindexed-foreign-key`: a TypeORM or MikroORM many-to-one relation, or a Drizzle foreign key, that no index
//! starts with, when the project builds its schema without migrations and its database does not index foreign keys.
mod drizzle;
mod entities;
mod fixes;
mod migrations;
mod schema;

use crate::typescript::rules::Context;
use crate::typescript::rules::persistence::orm_bindings::Orm;
use crate::typescript::rules::tree_sitter::unknown_field::directory_of;
use fixes::index_fix;
use schema::{Store, indexes_itself, schema_source};

const RULE: &str = "no-unindexed-foreign-key";
const WHY: &str = "Only MySQL indexes a foreign-key column by itself; PostgreSQL, SQL Server and SQLite do not, so every delete of a referenced row, and every join or lookup by the column, scans the whole table once it grows.";
const EXCEPTION: &str = "An exception fits only when the table is known to stay small.";

fn message(store: Store, property: &str, columns: &str) -> String {
    match store {
        Store::TypeOrm => format!(
            "The many-to-one relation {property} has no index on its join column. Add @Index() to the relation, or a class @Index whose first column is it. {WHY} {EXCEPTION}"
        ),
        Store::MikroOrm => format!(
            "The many-to-one relation {property} has no index on its foreign-key column. Add index: true to @ManyToOne, @Index() or @Unique() on the property, or a class @Index or @Unique whose first property is it. {WHY} {EXCEPTION}"
        ),
        Store::Drizzle => format!(
            "The foreign key on {property} has no index that starts with it. Add index().on({columns}) to the table's extra config, or .unique() on a single column. {WHY} {EXCEPTION}"
        ),
    }
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let mut found = Vec::new();
    for node in view.nodes() {
        if node.is("ClassDeclaration") || node.is("ClassExpression") {
            for relation in entities::unindexed_relations(scopes, node) {
                let store = if relation.orm == Orm::TypeOrm {
                    Store::TypeOrm
                } else {
                    Store::MikroOrm
                };
                found.push((relation.node, store, relation.property, String::new()));
            }
        } else if node.is("CallExpression") {
            for key in drizzle::unindexed_table_keys(scopes, node) {
                let columns = key
                    .columns
                    .iter()
                    .map(|column| format!("table.{column}"))
                    .collect::<Vec<_>>()
                    .join(", ");
                found.push((key.node, Store::Drizzle, key.columns.join(", "), columns));
            }
        }
    }
    if found.is_empty() {
        return;
    }
    let source = schema_source(&directory_of(context.file.path));
    if source.from_migrations {
        return;
    }
    for (node, store, property, columns) in found {
        if !indexes_itself(&source, store) {
            let fixes = index_fix(context, store, node);
            context.report_fixing(
                RULE,
                (node.start(), Some(node.end())),
                message(store, &property, &columns),
                &fixes,
            );
        }
    }
}
