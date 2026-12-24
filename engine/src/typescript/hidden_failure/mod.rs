//! `hidden-job-failure`: a queue consumer that hides its failure, so the queue counts the job as done. It finds nothing
//! yet.
use crate::cli::typescript::ListedProject;
use crate::engine::report;
use serde_json::json;

const COMMAND: &str = "hidden-job-failure";

pub fn run(args: &[String]) {
    let ListedProject { out, .. } = ListedProject::read(COMMAND, args, |_| true);
    let output = report::facts(COMMAND, Vec::new(), json!({ "findings": [] }));
    crate::cli::args::write(&out, &format!("{}\n", serde_json::to_string(&output).expect("json")));
}
