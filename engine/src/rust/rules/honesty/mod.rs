//! Rules (#4509) on what a test proves: it asserts something and does not wait a fixed time before asserting.
pub mod assertion;
mod outcome;
pub mod sleep;
#[cfg(test)]
mod tests;

use crate::rust::rules::support::{View, attributes};

/// A function the test runner runs.
struct Test<'f> {
    node: u32,
    name: &'f str,
    marks: Vec<&'f str>,
}

/// The `#[test]` functions of the file and those of test macros such as `#[tokio::test]`, ignored ones left out.
fn tests<'f>(view: &View<'f>) -> Vec<Test<'f>> {
    let functions = view.all().filter(|node| view.kind(*node) == "function_item");
    functions
        .filter_map(|node| {
            let marks = attributes(view, node);
            let path = |mark: &str| {
                mark.trim_start_matches("#[")
                    .split(['(', ']', ' '])
                    .next()
                    .map(str::to_string)
            };
            let runs = marks
                .iter()
                .any(|mark| path(mark).is_some_and(|path| path == "test" || path.ends_with("::test")));
            let ignored = marks.iter().any(|mark| path(mark).is_some_and(|path| path == "ignore"));
            let name = view.text(view.field(node, "name")?);
            (runs && !ignored).then_some(Test { node, name, marks })
        })
        .collect()
}

/// Whether the node is an assertion or a panic written as a macro.
fn asserts(view: &View, node: u32) -> bool {
    view.kind(node) == "macro_invocation"
        && view
            .field(node, "macro")
            .is_some_and(|name| view.text(name).rsplit("::").next().is_some_and(checking))
}

/// Whether a function or macro of this name checks something.
fn checking(name: &str) -> bool {
    [
        "assert",
        "panic",
        "unreachable",
        "check",
        "verify",
        "expect",
        "snapshot",
        "compare",
        "compile_fail",
    ]
    .iter()
    .any(|word| name.contains(word))
}
