mod tests;

use crate::engine::FileRule;
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;

const ID: &str = "no-ignored-failure-in-transaction";

#[derive(Default)]
pub struct IgnoredFailureInTransaction;

impl FileRule for IgnoredFailureInTransaction {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, _file: &SourceFile, _out: &mut Vec<Finding>) {}
}
