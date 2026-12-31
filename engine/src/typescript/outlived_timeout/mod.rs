//! `work-outlives-timeout`: work that goes on after the code has stopped waiting for it, and then does harm. A timeout
//! around a promise ends the wait and not the work.
mod after;
mod harm;
mod known;
mod message;
mod scan;
mod wait;
mod work;
pub(crate) mod world;

pub(crate) use scan::is_read;

use crate::cli::typescript::ListedProject;
use crate::engine::report;
use serde_json::json;

const COMMAND: &str = "work-outlives-timeout";

pub fn run(args: &[String]) {
    let ListedProject { out, project, names } = ListedProject::read(COMMAND, args, scan::is_read);
    let (findings, hand_backs) = scan::findings(COMMAND, &project, &names);
    let output = report::facts(COMMAND, hand_backs, json!({ "findings": findings }));
    crate::cli::args::write(&out, &format!("{}\n", serde_json::to_string(&output).expect("json")));
}
