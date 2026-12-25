mod copies;
mod findings;
mod names;
mod parts;
mod silent;
mod source;
mod worth;

use crate::engine::source::SourceFile;
use crate::typescript::ParsedFile;
pub use findings::findings;

pub const RULE: &str = "repeated-block";

const LONGEST: usize = 4;
const MINIMUM_TOKENS: usize = 28;

#[derive(Clone, Copy, Debug)]
pub struct Written {
    pub key: u64,
    pub from: u32,
    pub length: u8,
}

pub fn script(file: &ParsedFile) -> Vec<Written> {
    source::Source::script(file).blocks()
}

pub fn java(file: &SourceFile) -> Vec<Written> {
    source::Source::java(file).blocks()
}
