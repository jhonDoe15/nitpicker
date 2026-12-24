mod tests;

use crate::engine::FileRule;
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;

const ID: &str = "failed-read-as-empty";

#[derive(Default)]
pub struct FailedReadAsEmpty;

impl FileRule for FailedReadAsEmpty {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, _file: &SourceFile, _out: &mut Vec<Finding>) {}
}
