mod consumers;
mod judge;
mod losses;
mod message;
mod scan;

use crate::cli::typescript::ListedProject;
use crate::engine::report;
use serde_json::json;

const COMMAND: &str = "hidden-job-failure";

pub fn run(args: &[String]) {
    let ListedProject { out, project, names } = ListedProject::read(COMMAND, args, scan::is_read);
    let (findings, hand_backs) = scan::findings(COMMAND, &project, &names);
    let output = report::facts(COMMAND, hand_backs, json!({ "findings": findings }));
    crate::cli::args::write(&out, &format!("{}\n", serde_json::to_string(&output).expect("json")));
}
