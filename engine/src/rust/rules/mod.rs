//! The built-in Rust rules: forms of the shared design rules and rules from bugs fixed in the engine.
pub mod loops;
pub mod state;
pub mod support;
pub mod text;

use crate::engine::FileRule;

/// Every built-in Rust rule.
pub fn all() -> Vec<Box<dyn FileRule>> {
    vec![
        Box::new(text::byte_slice::UncheckedByteSlice),
        Box::new(text::pools::SkippedPoolSettings),
        Box::new(text::pools::IgnoredGlobalInit),
        Box::new(loops::early_exit::WorkBeforeEarlyExit),
        Box::new(loops::keyed_scan::RepeatedKeyedScan),
        Box::new(loops::pairing::FilteredPositionalPairing),
        Box::new(state::merge::ReplacingCollectionMerge),
        Box::new(state::worklist::ShrinkingWorklistJoin),
    ]
}

/// The ids of the built-in rules.
pub fn ids() -> Vec<&'static str> {
    all().iter().map(|rule| rule.id()).collect()
}

/// The lines a rule reports in a source, with the file named `path`, for tests.
#[cfg(test)]
pub fn lines(rule: &dyn FileRule, path: &str, text: &str) -> Vec<usize> {
    let tree = crate::engine::runner::parse_text(text, &crate::rust::Rust).expect("tree");
    let file = crate::engine::source::SourceFile { path: path.into(), text: text.to_string(), tree, names: Default::default(), lone_returns: Vec::new() };
    let mut out = Vec::new();
    rule.check(&file, &mut out);
    let mut found: Vec<usize> = out.iter().map(|found| found.line).collect();
    found.sort_unstable();
    found
}

/// The messages a rule reports in a source, for tests.
#[cfg(test)]
pub fn messages(rule: &dyn FileRule, text: &str) -> Vec<String> {
    let tree = crate::engine::runner::parse_text(text, &crate::rust::Rust).expect("tree");
    let file = crate::engine::source::SourceFile { path: "src/a.rs".into(), text: text.to_string(), tree, names: Default::default(), lone_returns: Vec::new() };
    let mut out = Vec::new();
    rule.check(&file, &mut out);
    out.sort_by_key(|found| (found.line, found.column));
    out.into_iter().map(|found| found.message).collect()
}
