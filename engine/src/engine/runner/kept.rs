//! The parsed files a visit keeps from its outline pass, so that the passes after it need not parse them again.
use crate::engine::source::SourceFile;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The memory the kept files of one visit may take. The files past it are parsed again.
const MOST_BYTES: usize = 32 << 20;

/// What is left of the memory for kept files.
pub struct Room(AtomicUsize);

impl Default for Room {
    fn default() -> Self {
        Room(AtomicUsize::new(MOST_BYTES))
    }
}

impl Room {
    /// The file to keep, or `None` when it no longer fits.
    pub fn keep(&self, file: SourceFile) -> Option<Arc<SourceFile>> {
        let size = file.text.len() + file.tree.bytes();
        self.0
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |left| left.checked_sub(size))
            .is_ok()
            .then(|| Arc::new(file))
    }
}

/// The kept files by the path they were read from, not by the text shown for it, which two files may share.
#[derive(Default)]
pub struct KeptFiles(HashMap<PathBuf, Arc<SourceFile>>);

impl KeptFiles {
    pub fn get(&self, path: &Path) -> Option<Arc<SourceFile>> {
        self.0.get(path).cloned()
    }
}

impl FromIterator<(PathBuf, Arc<SourceFile>)> for KeptFiles {
    fn from_iter<T: IntoIterator<Item = (PathBuf, Arc<SourceFile>)>>(files: T) -> Self {
        KeptFiles(files.into_iter().collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::source::{AttributesAbove, Names};
    use crate::java::Java;
    use std::sync::OnceLock;

    fn file(room: &Room, path: &str, text: &str) -> Option<(PathBuf, Arc<SourceFile>)> {
        let tree = crate::engine::runner::parse_text(text, &Java)?;
        let file = room.keep(SourceFile {
            path: path.to_string(),
            text: text.to_string(),
            tree,
            names: Names::default(),
            lone_returns: Vec::new(),
            above: AttributesAbove::default(),
            patterns: OnceLock::default(),
        })?;
        Some((path.into(), file))
    }

    #[test]
    fn keeps_files_only_while_they_fit() {
        let room = Room(AtomicUsize::new(1_000));
        let large = format!("class Large {{ {} }}", "int a;".repeat(100));
        let kept: KeptFiles = [
            file(&room, "Small.java", "class Small {}"),
            file(&room, "Large.java", &large),
            file(&room, "Other.java", "class Other {}"),
        ]
        .into_iter()
        .flatten()
        .collect();
        assert_eq!(kept.get(Path::new("Small.java")).unwrap().text, "class Small {}");
        assert!(kept.get(Path::new("Large.java")).is_none());
        assert!(kept.get(Path::new("Other.java")).is_some());
    }
}
