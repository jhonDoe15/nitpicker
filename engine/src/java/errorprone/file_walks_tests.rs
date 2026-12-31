//! The checks this sample reaches must not walk the whole file for one member: that way a class of 24,000 generated
//! lines took 265 s.
use super::ErrorProne;
use super::file_walks_sample::sources;
use crate::engine::finding::Finding;
use crate::engine::source::FILE_WALKS;
use crate::java::test_run::run;

/// Checks whose lookups the sample must keep reaching.
const REACHED: &[&str] = &[
    "ByteBufferBackingArray",
    "IdentifierName",
    "LockOnBoxedPrimitive",
    "MisusedWeekYear",
    "NonFinalStaticField",
    "RedundantNullCheck",
    "SynchronizeOnNonFinalField",
    "SystemConsoleNull",
    "UnnecessaryAnonymousClass",
    "UnnecessaryCheckNotNull",
];

fn walks(members: usize) -> (usize, Vec<Finding>) {
    FILE_WALKS.with(|walks| walks.set(0));
    let found = run(&format!("walks-{members}"), &sources(members), &ErrorProne);
    (FILE_WALKS.with(std::cell::Cell::get), found)
}

#[test]
fn many_members_walk_the_file_as_often_as_few() {
    let (many, found) = walks(40);
    for rule in REACHED {
        let reported = found.iter().filter(|finding| finding.rule == *rule).count();
        assert!(reported >= 40, "{rule} reported {reported} times");
    }
    assert_eq!(many, walks(2).0);
}
