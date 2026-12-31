//! The API server of the tsrs release that is linked into the engine, asked with plain calls.
use super::channel::{ERROR, RESPONSE};
use super::direct::Direct;
use super::direct::trees::Trees;
use super::held::Held;
use super::loads::Loads;
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError, Weak};
use tsrs_api::{Handler, Response, Session, SessionOptions};
use tsrs_vfs::osvfs;

/// A session of this process, closed when the last one that asks it is dropped.
struct Shared {
    session: Arc<Session>,
    /// By snapshot, alive while a project of it is asked directly. A tree is only good while its program is loaded.
    trees: Mutex<HashMap<u64, Weak<Trees>>>,
    loads: Loads,
    directory: String,
    libraries: String,
}

impl Shared {
    fn new(directory: String, libraries: String) -> Arc<Shared> {
        let options = SessionOptions::new(directory.clone(), libraries.clone(), Arc::new(osvfs::fs()), true);
        Arc::new(Shared {
            session: Session::new(options),
            trees: Mutex::default(),
            loads: Loads::default(),
            directory,
            libraries,
        })
    }
}

impl Drop for Shared {
    fn drop(&mut self) {
        self.session.close();
    }
}

/// The open session of each folder of library files. Whoever opens it while it is open asks the same one, whatever
/// project it is for, so the programs loaded at the same time share the files they parsed: the calls that a run's
/// server answers side by side, the lint of a call and the type check beside it. The lint sessions of one call also
/// share a program (`held.rs`); any other caller loads its own.
static OPEN: Mutex<Option<HashMap<String, Weak<Shared>>>> = Mutex::new(None);

#[derive(Clone)]
pub struct Linked(Arc<Shared>);

fn slashed(path: &Path) -> std::io::Result<String> {
    let absolute = std::path::absolute(path)?;
    let text = absolute
        .to_str()
        .ok_or_else(|| std::io::Error::other("the path is not Unicode"))?;
    Ok(text.replace('\\', "/"))
}

impl Linked {
    pub fn open(executable: &Path, directory: &Path) -> std::io::Result<Linked> {
        let real = std::fs::canonicalize(executable)?;
        let libraries = real
            .parent()
            .ok_or_else(|| std::io::Error::other("the compiler has no folder"))?;
        let (directory, libraries) = (slashed(directory)?, slashed(libraries)?);
        let mut open = OPEN.lock().unwrap_or_else(PoisonError::into_inner);
        let open = open.get_or_insert_default();
        if let Some(shared) = open.get(&libraries).and_then(Weak::upgrade) {
            return Ok(Linked(shared));
        }
        let shared = Shared::new(directory, libraries.clone());
        open.insert(libraries, Arc::downgrade(&shared));
        Ok(Linked(shared))
    }

    /// A session of the same compiler that nobody else joins.
    pub fn alone(&self) -> Linked {
        Linked(Shared::new(self.0.directory.clone(), self.0.libraries.clone()))
    }

    /// Lets nobody else join this session: one that failed part way may fail again for others.
    pub fn retire(&self) {
        let mut open = OPEN.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(open) = open.as_mut() {
            open.retain(|_, shared| !std::ptr::eq(shared.as_ptr(), Arc::as_ptr(&self.0)));
        }
    }

    /// The way to ask about one project of a snapshot without requests. Those who ask about one share its trees.
    /// With `joined`, the project is the one that another session loaded.
    pub fn direct(&self, asked: (u64, u64), joined: Option<Arc<Held>>) -> Result<Direct, String> {
        let mut open = self.0.trees.lock().unwrap_or_else(PoisonError::into_inner);
        open.retain(|_, trees| trees.strong_count() > 0);
        let trees = open.get(&asked.0).and_then(Weak::upgrade).unwrap_or_default();
        open.insert(asked.0, Arc::downgrade(&trees));
        drop(open);
        Direct::open(&self.0.session, trees, asked, joined)
    }

    /// The kind and the body of the answer, as the pipe would carry them.
    pub fn answer(&self, method: &str, payload: &[u8]) -> std::io::Result<(u8, Vec<u8>)> {
        match method {
            "createSnapshot" => self
                .0
                .loads
                .load(|| self.asked(method, payload), |late| drop(self.asked("release", late))),
            "release" => {
                let released = self.0.loads.release(payload, || self.asked(method, payload));
                released.unwrap_or_else(|| Ok((RESPONSE, Vec::new())))
            }
            _ => self.asked(method, payload),
        }
    }

    fn asked(&self, method: &str, payload: &[u8]) -> std::io::Result<(u8, Vec<u8>)> {
        Ok(match self.0.session.handle_request(method, payload) {
            Ok(Response::Json(text)) => (RESPONSE, text.into_bytes()),
            Ok(Response::Binary(bytes)) => (RESPONSE, bytes),
            Err(error) => (ERROR, error.to_string().into_bytes()),
        })
    }
}

#[cfg(test)]
#[path = "linked_tests.rs"]
mod tests;
