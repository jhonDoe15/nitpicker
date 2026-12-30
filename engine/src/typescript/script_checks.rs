//! The checks that read one script at a time, answered in one run, so that each file is parsed once for all of them.
use super::support::each_file::{FileCheck, each_file_for_all};
use super::{
    ignored_falsy, imported_state, lossy_json, overwritten, rescanned_stream, row_fetches, stale_copy,
    unchanged_search, unrounded_cents,
};

/// `script-checks --rules <rule,rule> --out <file> --project <folder> --files <list>`.
pub fn run(args: &[String]) {
    ignored_falsy::prepare(args);
    let known: [&dyn FileCheck; 10] = [
        &overwritten::halves::check(),
        &overwritten::merges::check(),
        &rescanned_stream::check(),
        &ignored_falsy::check(),
        &unrounded_cents::check(),
        &unchanged_search::check(),
        &imported_state::check(),
        &lossy_json::check(),
        &row_fetches::check(),
        &stale_copy::check(),
    ];
    each_file_for_all("script-checks", args, &known);
}
