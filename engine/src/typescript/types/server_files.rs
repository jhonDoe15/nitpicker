//! What the server has read, so a later project on the same server sees the files that changed in between.
use super::{Project, Server};
use serde_json::json;

/// When a file was last written and its length.
pub(super) type Stamp = (std::time::SystemTime, u64);

fn stamp(path: &str) -> Option<Stamp> {
    let metadata = std::fs::metadata(path).ok()?;
    Some((metadata.modified().ok()?, metadata.len()))
}

impl Server {
    /// The files of the program. They and the tsconfig are remembered as read, so that a later project
    /// on this server sees a file that changed in between.
    pub fn source_file_names(&mut self, project: &Project, tsconfig: &str) -> Result<Vec<String>, String> {
        let files: Vec<String> = self.read("getSourceFileNames", json!({ "snapshot": self.snapshot, "project": project.id }))?;
        let Ok(mut read) = self.read.lock() else { return Ok(files) };
        for path in files.iter().map(String::as_str).chain([tsconfig]) {
            if !read.contains_key(path) {
                let seen = stamp(path).map(|(written, length)| if written >= self.loading_since { (std::time::UNIX_EPOCH, u64::MAX) } else { (written, length) });
                read.insert(path.to_string(), seen);
            }
        }
        drop(read);
        Ok(files)
    }

    /// Files read before that changed or went away since, each forgotten until a program reads it again.
    pub(super) fn changed_files(&mut self) -> (Vec<String>, Vec<String>) {
        let mut changed = Vec::new();
        let mut deleted = Vec::new();
        let Ok(mut read) = self.read.lock() else { return (changed, deleted) };
        read.retain(|path, then| {
            let now = stamp(path);
            if now == *then {
                return true;
            }
            if now.is_some() { changed.push(path.clone()) } else { deleted.push(path.clone()) }
            false
        });
        if let Some(shared) = self.channel.shared() {
            shared.changes.record(changed.drain(..).chain(deleted.drain(..)));
            drop(read);
            let (paths, seen) = shared.changes.since(self.seen);
            self.seen = seen;
            (changed, deleted) = paths.into_iter().partition(|path| std::path::Path::new(path).exists());
        }
        changed.sort();
        deleted.sort();
        (changed, deleted)
    }
}
