//! The files dependency-cruiser starts a cruise from, gathered the way its `gather-initial-sources` walks the
//! directories it is given: every entry whose path matches neither the `exclude` nor the `doNotFollow` pattern, as
//! `RegExp.prototype.test` matches it, is followed when `stat` calls it a directory and kept when it has a scannable
//! extension and matches `includeOnly`. Anything the walk cannot answer the same way makes it give up, and the caller
//! hands the cruise to dependency-cruiser.
#[cfg(test)]
mod tests;
pub mod walk;
