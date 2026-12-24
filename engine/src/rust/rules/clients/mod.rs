mod tests;

use crate::engine::FileRule;
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;

pub const ID: &str = "no-http-client-per-call";

#[derive(Default)]
pub struct HttpClientPerCall;

impl FileRule for HttpClientPerCall {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, _file: &SourceFile, _out: &mut Vec<Finding>) {}
}
