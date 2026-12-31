//! `compare-findings`: matches the findings of a base and a head snapshot. Reads one JSON request from stdin and
//! writes the answer to stdout.
pub mod flow;
pub mod keys;
pub mod lines;
pub mod matching;
pub mod notices;
pub mod ratchet;
pub mod request;

use crate::cli::args;

pub fn run(rest: &[String]) {
    let mut arguments = args::Args::new("compare-findings", rest);
    if let Some(argument) = arguments.next() {
        arguments.unknown(&argument);
    }
    let text = std::io::read_to_string(std::io::stdin())
        .unwrap_or_else(|problem| args::fail(&format!("cannot read the request: {problem}")));
    let request: request::Request = serde_json::from_str(&text)
        .unwrap_or_else(|problem| args::fail(&format!("cannot read the request: {problem}")));
    let answer = match flow::compare(&request) {
        Ok(compared) => serde_json::to_string(&compared),
        Err(message) => serde_json::to_string(&serde_json::json!({ "error": message })),
    };
    println!("{}", answer.expect("json"));
}
