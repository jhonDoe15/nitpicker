//! The files of a run, each parsed once: whoever needs the tree of a listed file, the module tree of its crate
//! included, gets the one parse for as long as the run holds the file.
use super::normal;
use crate::engine::runner;
use crate::engine::source::SourceFile;
use crate::rust::Rust;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, OnceLock, PoisonError, Weak};

/// A file by the path it is listed under, parsed under that path whoever asks first.
struct Parse {
    path: PathBuf,
    file: OnceLock<Option<SourceFile>>,
}

impl Parse {
    fn new(path: PathBuf) -> Parse {
        let file = OnceLock::new();
        Parse { path, file }
    }

    fn file(&self) -> Option<&SourceFile> {
        self.file.get_or_init(|| runner::parse(&self.path, &Rust)).as_ref()
    }
}

type Held = HashMap<PathBuf, Weak<Parse>>;

/// The parses of the files that some run holds, by their normal path.
static HELD: LazyLock<Mutex<Held>> = LazyLock::new(Default::default);

fn held() -> MutexGuard<'static, Held> {
    HELD.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The parses kept beyond the runs that list them, while something holds a `Keeping`.
static KEPT: Mutex<Option<Vec<Arc<Parse>>>> = Mutex::new(None);

fn kept() -> MutexGuard<'static, Option<Vec<Arc<Parse>>>> {
    KEPT.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Keeps every parse until it is dropped, so that the runs of one process that read the same files parse each once.
pub struct Keeping(());

pub fn keeping() -> Keeping {
    kept().get_or_insert_default();
    Keeping(())
}

impl Drop for Keeping {
    fn drop(&mut self) {
        kept().take();
    }
}

/// The parse of the file listed under `path`: while parses are kept, the one some caller already asked for.
fn parse_of(path: &Path) -> Arc<Parse> {
    let key = normal(path);
    let mut held = held();
    let mut kept = kept();
    if kept.is_some()
        && let Some(known) = held.get(&key).and_then(Weak::upgrade)
        && known.path == path
    {
        return known;
    }
    let parse = Arc::new(Parse::new(path.to_path_buf()));
    held.insert(key, Arc::downgrade(&parse));
    if let Some(kept) = kept.as_mut() {
        kept.push(parse.clone());
    }
    parse
}

/// A file of the run. It is parsed when something first asks for it and kept for all that ask later.
pub struct Listed {
    pub path: PathBuf,
    pub shown: String,
    parse: Arc<Parse>,
}

impl Listed {
    pub fn new(path: PathBuf, shown: String) -> Listed {
        let parse = parse_of(&path);
        Listed { path, shown, parse }
    }

    /// `None` when the file cannot be read.
    pub fn file(&self) -> Option<&SourceFile> {
        self.parse.file()
    }
}

/// What `work` makes of the file at a normal path: from the parse a run holds or keeps, else from one made for it
/// alone. `None` when the file cannot be read.
pub fn parsed<T>(path: &Path, work: impl FnOnce(&SourceFile) -> T) -> Option<T> {
    let known = held().get(path).and_then(Weak::upgrade);
    let parse = known.unwrap_or_else(|| {
        let keeps = kept().is_some();
        if keeps {
            parse_of(path)
        } else {
            Arc::new(Parse::new(path.to_path_buf()))
        }
    });
    parse.file().map(work)
}
