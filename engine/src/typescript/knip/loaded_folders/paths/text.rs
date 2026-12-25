//! A path as far as the code spells it out: what is fixed at its start, and what a run adds to it.
use super::pattern::alternatives;
use crate::typescript::knip::files::paths;
use std::path::Path;

const DATA: [&str; 21] = [
    "json", "json5", "css", "scss", "sass", "less", "html", "txt", "md", "svg", "png", "jpg", "jpeg", "gif", "webp",
    "avif", "wasm", "node", "yaml", "yml", "graphql",
];
const GLOB: [char; 6] = ['*', '?', '{', '[', '(', '!'];
const FILE_URL: &str = "file://";

/// Whether a name ends as one of a file without code.
pub fn is_data(name: &str) -> bool {
    name.rsplit_once('.')
        .is_some_and(|(_, extension)| DATA.contains(&extension.to_ascii_lowercase().as_str()))
}

/// A parameter that a path starts with: the function, by where it starts, the position, and the property when the
/// function reads one of an object.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Slot {
    pub function: u32,
    pub index: usize,
    pub key: Option<String>,
}

/// What follows the fixed part: nothing, one name in the folder that the fixed part ends with, or any path.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tail {
    None,
    Name,
    Deep,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Text {
    pub start: Option<Slot>,
    pub fixed: String,
    pub tail: Tail,
    /// The fixed text after the last part that a run adds.
    pub end: String,
    /// The path starts at the working folder of the process.
    pub from_process: bool,
}

impl Text {
    pub fn fixed(text: impl Into<String>) -> Text {
        Text {
            start: None,
            fixed: text.into(),
            tail: Tail::None,
            end: String::new(),
            from_process: false,
        }
    }

    pub fn unknown() -> Text {
        Text {
            tail: Tail::Name,
            ..Text::fixed("")
        }
    }

    pub fn unknown_path() -> Text {
        Text {
            tail: Tail::Deep,
            ..Text::fixed("")
        }
    }

    pub fn process_folder(root: &Path) -> Text {
        Text {
            from_process: true,
            ..Text::fixed(root.to_string_lossy())
        }
    }

    pub fn given(slot: Slot) -> Text {
        Text {
            start: Some(slot),
            ..Text::fixed("")
        }
    }

    fn is_empty(&self) -> bool {
        self.start.is_none() && self.fixed.is_empty() && self.tail == Tail::None
    }

    pub fn is_absolute(&self) -> bool {
        self.start.is_some() || self.fixed.starts_with('/')
    }

    /// The text followed by `next`.
    pub fn then(self, next: Text) -> Text {
        let is_url = self.fixed == FILE_URL && self.start.is_none() && self.tail == Tail::None;
        if self.is_empty() || (is_url && next.is_absolute()) {
            return next;
        }
        let next = if next.start.is_some() { Text::unknown() } else { next };
        if self.tail == Tail::None {
            let fixed = self.fixed + &next.fixed;
            let is_folder = fixed.ends_with('/') || (fixed.is_empty() && self.start.is_some());
            let tail = if next.tail == Tail::Name && !is_folder {
                Tail::Deep
            } else {
                next.tail
            };
            return Text {
                fixed,
                tail,
                end: next.end,
                ..self
            };
        }
        let is_same_name = next.tail == Tail::None && !next.fixed.contains('/');
        let tail = if is_same_name { self.tail } else { Tail::Deep };
        let end = if next.tail == Tail::None {
            self.end + &next.fixed
        } else {
            next.end
        };
        Text { tail, end, ..self }
    }

    /// `path.join` of two parts; `path.resolve` when an absolute part starts anew.
    pub fn joined(self, next: Text, is_resolve: bool) -> Text {
        if self.is_empty() || (is_resolve && next.is_absolute()) {
            return next;
        }
        if next.is_empty() {
            return self;
        }
        let has_slash = self.tail == Tail::None && self.fixed.ends_with('/') || next.fixed.starts_with('/');
        if has_slash {
            self.then(next)
        } else {
            self.then(Text::fixed("/")).then(next)
        }
    }

    /// `new URL(relative, base)`.
    pub fn against(self, base: Text) -> Text {
        if self.is_absolute() {
            return self;
        }
        base.folder(true).then(self)
    }

    /// `path.dirname`, with the last slash when a URL is resolved against it.
    pub fn folder(mut self, keeps_slash: bool) -> Text {
        let cut = if keeps_slash {
            self.fixed.as_str()
        } else {
            self.fixed.trim_end_matches('/')
        };
        match cut.rfind('/') {
            Some(at) if self.tail != Tail::Deep => {
                self.fixed.truncate(if keeps_slash { at + 1 } else { at });
                Text {
                    tail: Tail::None,
                    end: String::new(),
                    ..self
                }
            }
            _ => Text::unknown_path(),
        }
    }

    /// The files that a glob pattern matches, by the choices that its braces leave.
    pub fn matches(self) -> Vec<Text> {
        if self.tail != Tail::None {
            return vec![self];
        }
        let texts = alternatives(&self.fixed)
            .into_iter()
            .map(|fixed| Text { fixed, ..self.clone() });
        texts.map(Text::matched).collect()
    }

    fn matched(mut self) -> Text {
        let Some(at) = self.fixed.find(GLOB) else {
            return self;
        };
        let pattern = self.fixed.split_off(at);
        let is_folder = self.fixed.is_empty() || self.fixed.ends_with('/');
        self.tail = if is_folder && !pattern.contains('/') && !pattern.contains("**") {
            Tail::Name
        } else {
            Tail::Deep
        };
        self.end = pattern
            .rsplit(['*', '?', '}', ']', ')'])
            .next()
            .unwrap_or_default()
            .to_string();
        self
    }

    /// A parameter replaced by what a call passes for it.
    pub fn with(&self, argument: &Text) -> Text {
        let rest = Text {
            start: None,
            ..self.clone()
        };
        if rest.fixed.is_empty() && rest.tail == Tail::Name {
            argument.clone().joined(rest, false)
        } else {
            argument.clone().then(rest)
        }
    }

    /// The absolute start of the paths that are loaded as modules; the whole path when a run adds nothing to it.
    pub fn loaded_from(&self, root: &Path) -> Option<String> {
        if self.start.is_some() || !self.fixed.starts_with('/') || is_data(&self.end) {
            return None;
        }
        let start = paths::normalize(&self.fixed);
        let is_root = Path::new(&start) == root;
        (!(self.from_process && is_root)).then_some(start)
    }
}
