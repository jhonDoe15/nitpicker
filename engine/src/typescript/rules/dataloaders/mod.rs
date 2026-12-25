//! `no-dataloader-batch-mismatch`: a DataLoader batch function that returns an empty array, asserts that a lookup per
//! key succeeds, or returns the rows of a query as they come instead of one entry per key in key order.
mod batches;
mod values;

use crate::typescript::rules::Context;
use values::{Kind, problems_of};

const RULE: &str = "no-dataloader-batch-mismatch";
const FORM: &str = "Build the result by mapping over the keys with one entry per key in the same order: `const byId = new Map(rows.map((row) => [row.id, row])); return keys.map((key) => byId.get(key) ?? null);` (or an `Error` for a key with no row).";

fn message(kind: Kind) -> String {
    let text = match kind {
        Kind::Empty => {
            "This batch function returns an empty array: a DataLoader needs exactly one entry per key, so callers get nothing (or the batch fails) when no row matched."
        }
        Kind::Lookup => {
            "This batch function asserts that a lookup for each key succeeds: a key with no row (a deleted record) gives `undefined` that reaches the caller as a value, or throws and fails every caller of the batch."
        }
        Kind::Unmapped => {
            "This batch function returns the rows of a query as they come instead of one entry per key in the order of the keys: values reach the wrong callers and a missing row shifts every entry after it."
        }
    };
    format!("{text} {FORM}")
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let Some(program) = view.nodes().find(|node| node.is("Program")) else {
        return;
    };
    let imports = crate::typescript::rules::writes::imports::imported_bindings(program);
    let mut found = Vec::new();
    for construct in view.nodes().filter(|node| node.is("NewExpression")) {
        let Some(batch) = batches::batch_of(construct, &imports, scopes) else {
            continue;
        };
        found.extend(problems_of(
            &batches::returned_values(batch.function),
            &batch.keys,
            scopes,
        ));
    }
    for (kind, node) in found {
        context.report_range(RULE, node.start(), Some(node.end()), message(kind));
    }
}
