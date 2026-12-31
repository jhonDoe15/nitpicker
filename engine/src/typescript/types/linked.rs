//! The API server of the tsrs release that is linked into the engine, asked with plain calls.
use super::channel::{ERROR, RESPONSE};
use super::direct::Direct;
use super::direct::trees::Trees;
use super::held::Held;
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError, Weak};
use tsrs_api::{Handler, Response, Session, SessionOptions};
use tsrs_vfs::osvfs;

/// A session of this process, closed when the last one that asks it is dropped.
struct Shared {
    session: Arc<Session>,
    /// Alive while a project of the session is asked directly.
    trees: Mutex<Weak<Trees>>,
}

impl Drop for Shared {
    fn drop(&mut self) {
        self.session.close();
    }
}

/// Every opened session by its folder and the folder of its library files. Two that are open at once share the files
/// they parsed. The lint sessions of one call also share a program (`held.rs`); any other session loads its own.
static OPEN: Mutex<Option<HashMap<(String, String), Weak<Shared>>>> = Mutex::new(None);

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
        let key = (slashed(directory)?, slashed(libraries)?);
        let mut open = OPEN.lock().unwrap_or_else(PoisonError::into_inner);
        let open = open.get_or_insert_default();
        if let Some(shared) = open.get(&key).and_then(Weak::upgrade) {
            return Ok(Linked(shared));
        }
        let options = SessionOptions::new(key.0.clone(), key.1.clone(), Arc::new(osvfs::fs()), true);
        let shared = Arc::new(Shared {
            session: Session::new(options),
            trees: Mutex::default(),
        });
        open.insert(key, Arc::downgrade(&shared));
        Ok(Linked(shared))
    }

    /// The way to ask about one project of a snapshot without requests. Projects open at once share their trees.
    /// With `joined`, the project is the one that another session loaded.
    pub fn direct(&self, asked: (u64, u64), joined: Option<Arc<Held>>) -> Result<Direct, String> {
        let mut open = self.0.trees.lock().unwrap_or_else(PoisonError::into_inner);
        let trees = open.upgrade().unwrap_or_default();
        *open = Arc::downgrade(&trees);
        drop(open);
        Direct::open(&self.0.session, trees, asked, joined)
    }

    /// The kind and the body of the answer, as the pipe would carry them.
    pub fn answer(&self, method: &str, payload: &[u8]) -> std::io::Result<(u8, Vec<u8>)> {
        Ok(match self.0.session.handle_request(method, payload) {
            Ok(Response::Json(text)) => (RESPONSE, text.into_bytes()),
            Ok(Response::Binary(bytes)) => (RESPONSE, bytes),
            Err(error) => (ERROR, error.to_string().into_bytes()),
        })
    }
}
