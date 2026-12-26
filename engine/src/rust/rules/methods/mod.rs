mod chain;
pub mod facts;
mod index;
#[cfg(test)]
mod tests;

pub use chain::called;
pub use facts::Facts;
pub use index::Index;

const STEP: char = '\u{1f}';
const TYPE: char = '=';
const RESULT: char = '@';
const FIELD: char = '.';
const METHOD: char = '#';
const OPENED: &str = "?";
const BEHIND: &str = "dyn ";
