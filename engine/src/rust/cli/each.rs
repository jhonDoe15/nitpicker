use crate::engine::source::SourceFile;
use crate::engine::{Language, guard};
use crate::rust::Rust;
use crate::rust::context::Listed;
use rayon::prelude::*;
use std::borrow::Borrow;

/// Each file parsed and checked against the guard, or why it is left out. A file given by value is dropped when its
/// work is done.
pub fn each<T: Send, F: Borrow<Listed>>(
    files: impl IntoParallelIterator<Item = F, Iter: IndexedParallelIterator>,
    command: &'static str,
    work: impl Fn(&SourceFile, &str) -> T + Sync,
) -> Vec<Result<T, (String, String)>> {
    files
        .into_par_iter()
        .map(|listed| {
            let listed = listed.borrow();
            let shown = &listed.shown;
            let parsed = || -> Result<T, String> {
                let file = listed.file().ok_or("cannot read or parse")?;
                if !guard::within_limit(&file.tree) {
                    return Err(guard::TOO_DEEP.to_string());
                }
                if Rust.broken(file) {
                    return Err("syntax error".to_string());
                }
                Ok(work(file, shown))
            };
            guard::file(command, shown, parsed)
                .and_then(|done| done)
                .map_err(|reason| (shown.clone(), reason))
        })
        .collect()
}
