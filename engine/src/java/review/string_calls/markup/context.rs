//! Texts for people who read logs and errors, where markup is no page.
use crate::java::review::source::{At, Source};

fn is_diagnostic_call(source: &Source, open: At) -> bool {
    if source.text(open) != "(" || !source.is_name(open - 1) {
        return false;
    }
    let name = source.text(open - 1);
    let logs = matches!(name, "warn" | "error" | "info" | "debug" | "trace" | "fail");
    name.ends_with("Exception")
        || name.ends_with("Error")
        || matches!(name, "require" | "check" | "error" | "checkNotNull")
        || (logs
            && matches!(
                source.text(open - 3),
                "log" | "logger" | "LOG" | "LOGGER" | "Assert" | "Assertions" | "Preconditions"
            ))
}

pub fn is_diagnostic(source: &Source, index: At) -> bool {
    source.openers(index).any(|open| is_diagnostic_call(source, open))
}
