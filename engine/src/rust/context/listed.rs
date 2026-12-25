//! The files of a run, each parsed once: whoever needs the tree of a listed file, the module tree of its crate
//! included, gets the one parse for as long as the run holds the file.
use crate::engine::runner;
use crate::engine::source::SourceFile;
use crate::rust::Rust;
use crate::rust::crates::normal;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, OnceLock, Weak};

type Parse = OnceLock<Option<SourceFile>>;

/// The parses of the files that some run holds, by their normal path.
static HELD: LazyLock<Mutex<HashMap<PathBuf, Weak<Parse>>>> = LazyLock::new(Default::default);

/// A file of the run. It is parsed when something first asks for it and kept for all that ask later.
pub struct Listed {
    pub path: PathBuf,
    pub shown: String,
    parse: Arc<Parse>,
}

impl Listed {
    pub fn new(path: PathBuf, shown: String) -> Listed {
        let parse = Arc::new(Parse::new());
        let mut held = HELD.lock().expect("held files");
        held.insert(normal(&path), Arc::downgrade(&parse));
        Listed { path, shown, parse }
    }

    /// `None` when the file cannot be read.
    pub fn file(&self) -> Option<&SourceFile> {
        read(&self.parse, &self.path)
    }
}

fn read<'p>(parse: &'p Parse, path: &Path) -> Option<&'p SourceFile> {
    parse.get_or_init(|| runner::parse(&path.to_path_buf(), &Rust)).as_ref()
}

/// What `work` makes of the file at a normal path: from the parse a run holds, else from one made for it alone.
/// `None` when the file cannot be read.
pub fn parsed<T>(path: &Path, work: impl FnOnce(&SourceFile) -> T) -> Option<T> {
    let held = HELD.lock().expect("held files").get(path).and_then(Weak::upgrade);
    read(&held.unwrap_or_default(), path).map(work)
}
