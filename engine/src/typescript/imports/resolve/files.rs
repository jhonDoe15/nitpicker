//! Files and folders the way enhanced-resolve tries them: the name as it is, the name plus each extension, then a
//! folder through the `main` field of its own `package.json` and its `index` file. Every step also reads the closest
//! `package.json` above it, and one that does not parse makes enhanced-resolve fail, so the engine gives no answer.
use super::{Resolver, Step, normalized, with_extension};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// Deeper `main` chains than this end in enhanced-resolve's recursion error; the engine gives no answer for them.
const MAIN_DEPTH: usize = 32;
const DESCRIPTION: &str = "package.json";

#[derive(Clone)]
pub(super) enum Description {
    Missing,
    Unparsed,
    Parsed(Option<String>),
}

fn read_description(dir: &Path) -> Description {
    let Ok(bytes) = std::fs::read(dir.join(DESCRIPTION)) else {
        return Description::Missing;
    };
    let Ok(text) = String::from_utf8(bytes) else {
        return Description::Unparsed;
    };
    match serde_json::from_str::<Value>(&text) {
        Ok(value) if value.is_object() || value.is_array() => {
            Description::Parsed(value.get("main").and_then(Value::as_str).map(str::to_string))
        }
        _ => Description::Unparsed,
    }
}

impl Resolver {
    pub(super) fn description(&self, dir: &Path) -> Description {
        if let Some(found) = self.descriptions.lock().expect("descriptions").get(dir) {
            return found.clone();
        }
        let found = read_description(dir);
        self.descriptions
            .lock()
            .expect("descriptions")
            .insert(dir.to_path_buf(), found.clone());
        found
    }

    /// Whether the closest `package.json` at or above `dir` parses, or there is none.
    pub(super) fn described(&self, dir: &Path) -> bool {
        for folder in dir.ancestors() {
            match self.description(folder) {
                Description::Missing => {}
                Description::Unparsed => return false,
                Description::Parsed(_) => return true,
            }
        }
        true
    }

    /// The raw-file step: `target` as it is, then `target` plus each extension.
    pub(super) fn as_file(&self, target: &Path) -> Step {
        if !self.described(target.parent().unwrap_or(Path::new("/"))) {
            return Err(());
        }
        if target.is_file() {
            return Ok(Some(target.to_path_buf()));
        }
        Ok(self
            .extensions
            .iter()
            .map(|extension| with_extension(target, extension))
            .find(|file| file.is_file()))
    }

    /// `target` as a file, else as a folder. `tried` is the `package.json` whose `main` led here, which is not used
    /// twice.
    pub(super) fn file_or_directory(&self, target: &Path, tried: Option<&Path>, depth: usize) -> Step {
        if let Some(found) = self.as_file(target)? {
            return Ok(Some(found));
        }
        if !target.is_dir() {
            return Ok(None);
        }
        self.directory(target, tried, depth)
    }

    fn directory(&self, dir: &Path, tried: Option<&Path>, depth: usize) -> Step {
        if !self.described(dir) {
            return Err(());
        }
        if let Description::Parsed(Some(main)) = self.description(dir) {
            let own = dir.join(DESCRIPTION);
            if tried != Some(own.as_path())
                && !main.is_empty()
                && main != "."
                && main != "./"
                && let Some(found) = self.main(dir, &main, &own, depth)?
            {
                return Ok(Some(found));
            }
        }
        self.as_file(&dir.join("index"))
    }

    fn main(&self, dir: &Path, main: &str, own: &Path, depth: usize) -> Step {
        if depth >= MAIN_DEPTH || main.starts_with('/') || main.contains(['\\', '\0', '?']) {
            return Err(());
        }
        let explicit = main.starts_with("./") || main.starts_with("../");
        let relative = if explicit {
            main.to_string()
        } else {
            format!("./{main}")
        };
        let target: PathBuf = normalized(&dir.join(relative));
        if !main.ends_with('/') && target == dir {
            return Err(());
        }
        if !main.ends_with('/') {
            return self.file_or_directory(&target, Some(own), depth + 1);
        }
        if target.is_dir() {
            self.directory(&target, Some(own), depth + 1)
        } else {
            Ok(None)
        }
    }
}
