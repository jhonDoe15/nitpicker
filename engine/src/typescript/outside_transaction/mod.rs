//! `query-outside-transaction`: a query inside a transaction that runs on another connection. Finds nothing yet.
use crate::cli::typescript::ListedProject;
use crate::engine::report;
use serde_json::json;

const COMMAND: &str = "query-outside-transaction";

pub fn run(args: &[String]) {
    let ListedProject { out, .. } = ListedProject::read(COMMAND, args, |_| true);
    let output = report::facts(COMMAND, Vec::new(), json!({ "findings": [] }));
    crate::cli::args::write(&out, &format!("{}\n", serde_json::to_string(&output).expect("json")));
}
