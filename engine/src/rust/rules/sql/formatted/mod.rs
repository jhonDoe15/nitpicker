mod assigned;
mod pieces;
mod quoted;
#[cfg(test)]
mod tests;
mod values;

use crate::engine::FileRule;
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::rules::crates::{model_of, resolved};
use crate::rust::rules::per_item::shape::deferred::skipped_file;
use crate::rust::rules::support::{View, arguments, callee, in_test, receiver, report};
use pieces::Reader;
use values::Sources;

const ID: &str = "no-formatted-sql-query";

const DRIVERS: &[&str] = &[
    "sqlx",
    "tokio-postgres",
    "postgres",
    "deadpool-postgres",
    "rusqlite",
    "diesel",
];

const FUNCTIONS: &[&str] = &[
    "sqlx::query",
    "sqlx::query_as",
    "sqlx::query_as_with",
    "sqlx::query_scalar",
    "sqlx::query_scalar_with",
    "sqlx::query_with",
    "sqlx::raw_sql",
    "diesel::sql_query",
    "diesel::dsl::sql_query",
];

const METHODS: &[&str] = &[
    "query",
    "query_one",
    "query_opt",
    "query_raw",
    "query_row",
    "query_map",
    "execute",
    "execute_batch",
    "batch_execute",
    "simple_query",
    "prepare",
    "prepare_cached",
    "fetch",
    "fetch_all",
    "fetch_one",
    "fetch_optional",
];

pub struct FormattedQuery;

impl FileRule for FormattedQuery {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        let model = model_of(file);
        if skipped_file(file) || !DRIVERS.iter().any(|driver| model.dependency(driver).is_some()) {
            return;
        }
        let view = View::of(file);
        let bindings = view.bindings();
        let reader = Reader {
            view: &view,
            bindings: &bindings,
        };
        let sources = Sources::of(&view, &bindings);
        let mut reported = Vec::new();
        for call in view.all().filter(|node| view.kind(*node) == "call_expression") {
            let Some(sql) = statement(&view, call) else { continue };
            let pieces = reader.read(sql);
            let Some(value) = quoted::values(&pieces)
                .into_iter()
                .find(|value| sources.breaks(*value, call))
            else {
                continue;
            };
            if !reported.contains(&value) && !in_test(&view, call) {
                reported.push(value);
                report(&view, value, ID, message(view.text(value)), out);
            }
        }
    }
}

fn statement(view: &View, call: u32) -> Option<u32> {
    let sql = arguments(view, call).first().copied()?;
    let name = callee(view, call)?;
    let runs = match receiver(view, call) {
        Some(_) => METHODS.contains(&name),
        None => {
            (name.contains("query") || name.contains("sql"))
                && resolved(view, call).is_some_and(|path| FUNCTIONS.contains(&path.as_str()))
        }
    };
    runs.then_some(sql)
}

fn message(value: &str) -> String {
    format!(
        "`{value}` is put between the quotes of an SQL string as it is, so a value with a quote in it ends the string: \
         the statement breaks, or runs what the value says. Bind it as a parameter, or double its quotes where the \
         statement takes none."
    )
}
