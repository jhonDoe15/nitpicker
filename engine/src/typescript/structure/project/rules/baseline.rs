//! The files of the project as they were before a change.
use super::super::definition::plain;
use crate::project::facts::siblings::Before;
use crate::typescript::structure::reuse::{Form, definitions_of};
use crate::typescript::tree::Tree;
use crate::typescript::with_tokens;
use serde::Deserialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const PASS: &str = "structure";

/// The checkout to compare with, `None` without one, and the path a file had there when it was another one.
#[derive(Deserialize)]
pub struct Baseline {
    root: Option<PathBuf>,
    #[serde(default)]
    moved: HashMap<String, String>,
}

fn definitions(path: &Path, text: &str) -> Before {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let read = || {
        with_tokens(&path.to_string_lossy(), text, |file| {
            if !file.has_tree {
                return Vec::new();
            }
            let found = definitions_of(file, &Tree::of(file.program), Form::Compared);
            found.into_iter().map(|found| plain(found, Form::Compared)).collect()
        })
    };
    Before {
        is_unchanged: false,
        definitions: crate::engine::guard::file(PASS, &path.to_string_lossy(), read).unwrap_or_default(),
    }
}

impl Baseline {
    pub fn exists(&self) -> bool {
        self.root.is_some()
    }

    /// What a file of `project` was. One the baseline does not have counts as new.
    pub fn read(&self, project: &Path, file: &str) -> Before {
        let Some(root) = &self.root else {
            return Before::default();
        };
        let path = root.join(self.moved.get(file).map_or(file, String::as_str));
        let (Ok(before), Ok(now)) = (std::fs::read(&path), std::fs::read(project.join(file))) else {
            return Before::default();
        };
        if before == now {
            return Before {
                is_unchanged: true,
                ..Before::default()
            };
        }
        definitions(&path, &String::from_utf8_lossy(&before))
    }
}
