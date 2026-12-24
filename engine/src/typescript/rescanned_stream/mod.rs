//! `rescanned-stream-text`: a message that arrives in chunks and is searched, copied or parsed again from its start for
//! every chunk. Finds nothing yet: `tests/rescanned_stream` says what it has to report.
use crate::typescript::support::each_file::{Check, each_file, has_extension};
use std::collections::BTreeMap;

const COMMAND: &str = "rescanned-stream-text";
const EXTENSIONS: [&str; 8] = ["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs"];

pub fn run(args: &[String]) {
    let considered = |relative: &str| has_extension(relative, &EXTENSIONS);
    each_file(COMMAND, args, Check { considered, concerned: |_| true, found: |_| Some(BTreeMap::new()) });
}
