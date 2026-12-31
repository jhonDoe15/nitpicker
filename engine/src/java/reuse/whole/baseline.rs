//! The Java and Kotlin files as they were before a change.
use super::{Source, compared};
use crate::engine::guard;
use crate::java::reuse::definitions;
use crate::project::facts;
use crate::project::facts::siblings::Before;
use serde::Deserialize;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;

/// The folder of the earlier project, and the path a file had there when it was another one.
#[derive(Deserialize)]
pub struct Baseline {
    root: PathBuf,
    #[serde(default)]
    moved: HashMap<String, String>,
}

fn definitions_of(text: &str, kotlin: bool) -> Vec<facts::Definition> {
    let parsed = definitions::read(text, kotlin);
    let definition = |definition| facts::Definition {
        text: Some(parsed.text(definition)),
        ..compared(&parsed, definition, true)
    };
    parsed.definitions.iter().map(definition).collect()
}

impl Baseline {
    /// Gives a file of the project as it was. One that was not there counts as new, and so does one that cannot be
    /// read, which `unread` then names.
    pub fn reader<'f>(&'f self, files: &'f [Source], unread: &'f RefCell<Vec<String>>) -> impl Fn(&str) -> Before + 'f {
        let texts: HashMap<&str, &str> = files.iter().map(|file| (&*file.display, &*file.text)).collect();
        move |file| {
            let path = self.root.join(self.moved.get(file).map_or(file, String::as_str));
            if !path.exists() {
                return Before::default();
            }
            let before = crate::cli::args::read_bytes(&path.to_string_lossy());
            let before = String::from_utf8_lossy(&before);
            if texts.get(file).is_some_and(|now| *now == before) {
                return Before {
                    is_unchanged: true,
                    ..Before::default()
                };
            }
            let read = || definitions_of(&before, file.ends_with(".kt"));
            Before {
                is_unchanged: false,
                definitions: guard::file(super::COMMAND, file, read).unwrap_or_else(|_| {
                    unread.borrow_mut().push(file.to_string());
                    Vec::new()
                }),
            }
        }
    }
}
