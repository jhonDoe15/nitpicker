//! One pass over the files of a project for every check that starts by reading them one at a time. Each file is read and
//! parsed once, whichever of the checks look at it, and each check then answers from what it kept of the files.
mod command;
mod opened;
mod session;
#[cfg(test)]
mod tests;

pub use command::{run, step};
pub use opened::{Opened, opened};
pub use session::SESSION_UNITS;

use rayon::prelude::*;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::OnceLock;

/// A check of the pass, with the arguments it was given.
pub trait Step: Sync {
    /// Where the files are that it reads.
    fn files(&self) -> Vec<PathBuf>;
    /// Reads the file at this place of `files`, on any thread.
    fn read(&self, at: usize, file: &Opened);
    /// Writes the answer, once every file is read.
    fn finish(self: Box<Self>);
}

/// What a step kept of each of its files, by the file's place.
pub struct Kept<T>(Vec<OnceLock<T>>);

impl<T> Kept<T> {
    pub fn of(files: usize) -> Kept<T> {
        Kept((0..files).map(|_| OnceLock::new()).collect())
    }

    pub fn keep(&self, at: usize, read: T) {
        assert!(self.0[at].set(read).is_ok(), "a file is read once");
    }

    pub fn into_files(self) -> impl Iterator<Item = T> {
        self.0
            .into_iter()
            .map(|read| read.into_inner().expect("every file is read"))
    }
}

/// Reads the files of all the steps.
fn read(steps: &[&dyn Step]) {
    let mut readers: BTreeMap<PathBuf, Vec<(usize, usize)>> = BTreeMap::new();
    for (step, asked) in steps.iter().enumerate() {
        for (at, file) in asked.files().into_iter().enumerate() {
            readers.entry(file).or_default().push((step, at));
        }
    }
    readers.par_iter().for_each(|(path, readers)| {
        opened(path, |file| {
            for (step, at) in readers {
                steps[*step].read(*at, file);
            }
        });
    });
}

/// Runs one step on its own.
pub fn over(step: Box<dyn Step>) {
    read(&[&*step]);
    step.finish();
}
