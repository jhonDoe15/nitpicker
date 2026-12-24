mod tests;

use crate::engine::FileRule;
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;

pub const ID: &str = "no-unbuffered-file-io";

#[derive(Default)]
pub struct UnbufferedFileIo;

impl FileRule for UnbufferedFileIo {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, _file: &SourceFile, _out: &mut Vec<Finding>) {}
}
