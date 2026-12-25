//! `misstated-limit`: a check that refuses a value and a text beside it that names another limit. Finds nothing yet:
//! `tests/misstated_limit` says what it has to report.
use crate::cli::typescript::ListedProject;
use crate::engine::report;
use crate::stated::facts;
use serde_json::json;

const COMMAND: &str = "misstated-limit";

pub fn run(args: &[String]) {
    let considered = |name: &str| facts::family(name).is_some() && !facts::is_test(name);
    let ListedProject { out, .. } = ListedProject::read(COMMAND, args, considered);
    let output = report::facts(COMMAND, Vec::new(), json!({ "findings": [] }));
    crate::cli::args::write(&out, &format!("{}\n", serde_json::to_string(&output).expect("json")));
}
