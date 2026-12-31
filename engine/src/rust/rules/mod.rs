//! The built-in Rust rules: forms of the shared design rules rules from bugs fixed in the engine, and rules on
//! code the language has a simpler form for.
mod certain;
pub mod clients;
pub mod crates;
pub mod dropped;
pub mod failures;
pub mod files;
pub mod flags;
pub mod honesty;
pub mod http;
pub mod images;
pub mod locks;
pub mod loops;
#[cfg(test)]
mod marked;
pub mod memory;
pub mod methods;
pub mod order;
pub mod per_item;
pub mod repository;
pub mod responses;
pub mod serde;
pub mod shape;
pub mod sort_keys;
pub mod sql;
pub mod state;
pub mod support;
pub mod temp;
pub mod text;
pub mod timeouts;
pub mod tokio;
pub mod unsafety;
pub mod unused;
pub mod wiring;

use crate::engine::FileRule;

/// Every built-in Rust rule.
pub fn all() -> Vec<Box<dyn FileRule>> {
    let mut rules: Vec<Box<dyn FileRule>> = vec![
        Box::new(text::byte_slice::UncheckedByteSlice),
        Box::new(text::pools::SkippedPoolSettings),
        Box::new(text::pools::IgnoredGlobalInit),
        Box::new(loops::early_exit::WorkBeforeEarlyExit),
        Box::new(loops::keyed_scan::RepeatedKeyedScan::default()),
        Box::new(loops::pairing::FilteredPositionalPairing),
        Box::new(state::merge::ReplacingCollectionMerge),
        Box::new(state::worklist::ShrinkingWorklistJoin),
        Box::new(loops::front_shift::VecFrontShift),
        Box::new(self::serde::untagged::ShadowedUntaggedVariant),
        Box::new(self::serde::skipped::UnreadableSkippedField),
        Box::new(shape::derive::HandwrittenDerive),
        Box::new(wiring::BypassedCollaborator),
        Box::new(per_item::io::IoInLoop::default()),
        Box::new(per_item::regex::RegexPerCall::default()),
        Box::new(order::hash::HashOrderOutput),
        Box::new(temp::shared_path::SharedTempPath),
        Box::new(images::moving_tag::MovingImage),
        Box::new(flags::BooleanFlagParameter::default()),
        Box::new(timeouts::client::ClientWithoutTimeout::default()),
        Box::new(responses::UncheckedResponseJson),
        Box::new(honesty::assertion::TestWithoutAssertion),
        Box::new(honesty::sleep::SleepBeforeAssertion),
        Box::new(sql::UncommittedTransaction),
        Box::new(failures::in_transaction::IgnoredFailureInTransaction::default()),
        Box::new(failures::as_empty::FailedReadAsEmpty::default()),
        Box::new(failures::never_found::NotFoundNeverReturned::default()),
        Box::new(sql::formatted::FormattedQuery),
        Box::new(http::axum_paths::AxumPathSyntax),
        Box::new(memory::UnboundedInputAllocation),
        Box::new(unsafety::DanglingRawPointer),
        Box::new(repository::InheritedGitEnvironment),
        Box::new(tokio::blocking::BlockingCallInAsync),
        Box::new(tokio::unflushed::UnflushedAsyncWriter),
        Box::new(tokio::select::CancelUnsafeSelect::default()),
        Box::new(unused::UnusedPublicItem::default()),
        Box::new(files::UnbufferedFileIo::default()),
        Box::new(clients::HttpClientPerCall::default()),
        Box::new(certain::CertainResult::default()),
        Box::new(certain::RemovedInTests),
        Box::new(dropped::SilentErrorDrop::default()),
        Box::new(sort_keys::AllocatingSortKey),
    ];
    rules.extend(locks::rules());
    rules
}

/// The ids of the built-in rules.
pub fn ids() -> Vec<&'static str> {
    all().iter().map(|rule| rule.id()).collect()
}

/// The findings a rule reports in a source, with the file named `path`, in the order of their places, for tests.
#[cfg(test)]
fn found(rule: &dyn FileRule, path: &str, text: &str) -> Vec<crate::engine::finding::Finding> {
    let tree = crate::engine::runner::parse_text(text, &crate::rust::Rust).expect("tree");
    let file = crate::engine::source::SourceFile {
        path: path.into(),
        text: text.to_string(),
        tree,
        names: Default::default(),
        lone_returns: Vec::new(),
        above: Default::default(),
        patterns: Default::default(),
    };
    let mut out = Vec::new();
    rule.check(&file, &mut out);
    out.sort_by_key(|found| (found.line, found.column));
    out
}

/// The findings a rule reports in a file read from disk, its path taken from the engine's folder, for tests that check
/// a rule on fixture crates.
#[cfg(test)]
pub fn found_in(rule: &dyn FileRule, path: &str) -> Vec<crate::engine::finding::Finding> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    found(rule, &path.to_string_lossy(), &text)
}

/// The lines a rule reports in a source, with the file named `path`, for tests.
#[cfg(test)]
pub fn lines(rule: &dyn FileRule, path: &str, text: &str) -> Vec<usize> {
    found(rule, path, text).iter().map(|found| found.line).collect()
}

/// The messages a rule reports in a source, for tests.
#[cfg(test)]
pub fn messages(rule: &dyn FileRule, text: &str) -> Vec<String> {
    found(rule, "src/a.rs", text)
        .into_iter()
        .map(|found| found.message)
        .collect()
}

/// The line and column of each finding a rule reports in a source, for tests that pin where a finding points.
#[cfg(test)]
pub fn places(rule: &dyn FileRule, text: &str) -> Vec<(usize, usize)> {
    found(rule, "src/a.rs", text)
        .iter()
        .map(|found| (found.line, found.column))
        .collect()
}
