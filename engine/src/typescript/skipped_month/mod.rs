//! `skipped-month`: a month added to a day that the next month does not have. Finds nothing yet.
use crate::cli::typescript::ListedProject;
use crate::engine::report;
use serde_json::json;

const COMMAND: &str = "skipped-month";

pub fn run(args: &[String]) {
    let ListedProject { out, .. } = ListedProject::read(COMMAND, args, |_| true);
    let output = report::facts(COMMAND, Vec::new(), json!({ "findings": [], "handBacks": [] }));
    crate::cli::args::write(&out, &format!("{}\n", serde_json::to_string(&output).expect("json")));
}
