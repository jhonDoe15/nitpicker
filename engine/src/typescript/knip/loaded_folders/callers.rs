//! Which functions each file calls, so that a round reads only the files that call one of its functions.
use super::exported::{Exports, Place};
use super::loads::{Helpers, all_called};
use super::{Project, Source};
use rayon::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};
use std::path::PathBuf;

#[derive(Default)]
pub struct Callers {
    exports: Exports,
    called: FxHashMap<PathBuf, FxHashSet<Place>>,
}

impl Callers {
    pub fn exports(&self) -> &Exports {
        &self.exports
    }

    /// Reads what the wanted files call, once for all rounds.
    pub fn learn(&mut self, project: &Project, is_wanted: impl Fn(&Source) -> bool + Sync) {
        let is_new = |source: &Source| !self.called.contains_key(&source.file) && is_wanted(source);
        let found = project.each(is_new, |module| vec![all_called(module)]);
        let pairs = found
            .iter()
            .flat_map(|(file, origins)| origins.iter().map(move |origin| (file.as_path(), origin)));
        self.exports.read_ahead(pairs);
        let exports = &self.exports;
        let placed = found.into_par_iter().map(|(file, origins)| {
            let places = origins
                .iter()
                .filter_map(|origin| exports.place(&file, origin))
                .collect();
            (file, places)
        });
        let placed: Vec<(PathBuf, FxHashSet<Place>)> = placed.collect();
        self.called.extend(placed);
    }

    /// Whether the file calls one of the functions.
    pub fn call(&self, source: &Source, helpers: &Helpers) -> bool {
        let called = self.called.get(&source.file);
        called.is_some_and(|called| called.iter().any(|place| helpers.contains_key(place)))
    }
}
