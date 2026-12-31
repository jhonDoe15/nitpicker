use super::Key;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub struct Asked {
    names: HashSet<String>,
    files: HashSet<PathBuf>,
}

fn names_in(text: &str) -> impl Iterator<Item = &str> {
    text.split(|letter: char| !letter.is_alphanumeric() && letter != '_' && letter != '$')
        .filter(|name| !name.is_empty())
}

impl Asked {
    pub fn of<'k>(keys: impl IntoIterator<Item = &'k Key>) -> Asked {
        let (mut names, mut files) = (HashSet::new(), HashSet::new());
        for key in keys {
            names.extend(key.name.rsplit('.').next().map(str::to_string));
            files.insert(key.file.clone());
            let whole = key.file.with_extension("");
            let stem = whole
                .file_name()
                .filter(|name| *name != "index")
                .or(whole.parent().and_then(Path::file_name));
            if !key.name.contains('.') {
                names.extend(
                    stem.and_then(|stem| names_in(stem.to_str()?).last())
                        .map(str::to_string),
                );
            }
        }
        Asked { names, files }
    }

    pub fn is_in(&self, path: &Path, text: &str) -> bool {
        self.files.contains(path) || names_in(text).any(|name| self.names.contains(name))
    }
}
