//! The tables a file reads through an ORM and the soft-delete columns and filter helpers each read applies:
//! `read:<table>#<n>`, `guard:<table>:col:<column>#<n>` and `guard:<table>:fn:<helper>#<n>`, where `n` counts the
//! reads of that table in the file, so that every read is its own entry.
use crate::typescript::rules::jobs::item_work::is_consumed;
use crate::typescript::rules::queries::soft_delete::read_mentions::read_mentions;
use crate::typescript::rules::support::view::View;
use std::collections::HashMap;

const MAX_READS_PER_TABLE: usize = 40;
const NO_TABLE: &str = "undefined";
const ORMS: [&str; 7] = ["prisma", "kysely", "drizzle", "typeorm", "knex", "mikro", "sequelize"];

pub fn evidence(view: &View) -> Vec<String> {
    let orms = ORMS.map(String::from);
    let mut reads: HashMap<String, usize> = HashMap::new();
    let mut found = Vec::new();
    let calls = view.program().subtree().filter(|node| node.is("CallExpression"));
    let entries = calls
        .filter(|call| is_consumed(*call))
        .filter_map(|call| read_mentions(call, &orms))
        .filter(|read| !read.acknowledged)
        .flat_map(|read| read.tables);
    for entry in entries {
        let table = entry.table.as_deref().unwrap_or(NO_TABLE);
        let ordinal = reads.entry(table.to_string()).or_default();
        *ordinal += 1;
        if *ordinal > MAX_READS_PER_TABLE {
            continue;
        }
        found.push(format!("read:{table}#{ordinal}"));
        let columns = entry.columns.iter().map(|(_, column)| ("col", column));
        let helpers = entry.helpers.iter().map(|helper| ("fn", helper));
        found.extend(
            columns
                .chain(helpers)
                .map(|(kind, name)| format!("guard:{table}:{kind}:{name}#{ordinal}")),
        );
    }
    found
}
