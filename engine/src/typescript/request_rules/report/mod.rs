//! Judges every parameter that a handler takes under each application that reaches it, and words the findings.
mod applications;
mod fields;
mod handlers;
mod messages;

pub use applications::{File, applications};
pub use handlers::findings;

use std::collections::BTreeMap;
use std::path::PathBuf;

/// What is reported at a place: the message, and the name the finding is recognised by.
pub struct Said {
    pub message: String,
    pub subject: String,
}

/// Where a finding stands and what it says. The first that is said at a place stays.
pub type Findings = BTreeMap<(PathBuf, (usize, usize)), Said>;

fn say(findings: &mut Findings, file: PathBuf, place: (usize, usize), subject: &str, message: String) {
    findings.entry((file, place)).or_insert_with(|| Said {
        message,
        subject: subject.to_string(),
    });
}
