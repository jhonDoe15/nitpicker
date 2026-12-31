//! One file of the pass. What the checks need of it is worked out for the first one that asks.
use crate::engine::files;
use crate::engine::source::text_of;
use crate::stated::facts::is_generated;
use crate::typescript::resolve::Side;
use crate::typescript::{SharedFile, tokens_in};
use oxc_allocator::Allocator;
use std::cell::OnceCell;
use std::path::Path;
use std::sync::Arc;

/// What an opened file borrows from.
struct Held {
    path: String,
    bytes: std::io::Result<Arc<Vec<u8>>>,
    text: OnceCell<String>,
    allocator: Allocator,
}

impl Held {
    fn of(path: &Path) -> Held {
        Held {
            path: path.to_string_lossy().into_owned(),
            bytes: files::read(path),
            text: OnceCell::new(),
            allocator: Allocator::default(),
        }
    }
}

/// Looks at a file on its own.
pub fn opened<R>(path: &Path, look: impl FnOnce(&Opened) -> R) -> R {
    let held = Held::of(path);
    look(&Opened::of(&held))
}

pub struct Opened<'a> {
    held: &'a Held,
    parsed: OnceCell<SharedFile<'a>>,
    side: OnceCell<Side<'a>>,
    generated: OnceCell<bool>,
}

impl<'a> Opened<'a> {
    fn of(held: &'a Held) -> Opened<'a> {
        Opened {
            held,
            parsed: OnceCell::new(),
            side: OnceCell::new(),
            generated: OnceCell::new(),
        }
    }

    pub fn path(&self) -> &'a str {
        &self.held.path
    }

    pub fn bytes(&self) -> Result<&'a [u8], &'a std::io::Error> {
        self.held.bytes.as_ref().map(|bytes| bytes.as_slice())
    }

    /// The text as `engine::source::read_text` gives it.
    pub fn text(&self) -> Option<&'a str> {
        let bytes = self.bytes().ok()?;
        Some(self.held.text.get_or_init(|| text_of(bytes)))
    }

    /// Whether a tool wrote the file, by what its text says.
    pub fn is_generated(&self) -> bool {
        *self.generated.get_or_init(|| self.text().is_some_and(is_generated))
    }

    fn parsed(&self, text: &'a str) -> &SharedFile<'a> {
        self.parsed
            .get_or_init(|| tokens_in(&self.held.allocator, self.path(), text).into())
    }

    /// Runs over the file as `typescript::with_tokens` parses it. A check that reads the bytes another way than `text`
    /// does, such as with their carriage returns, gets a parse of its own where that makes a difference.
    pub fn script<R>(&self, text: &str, run: impl FnOnce(&SharedFile) -> R) -> R {
        match self.text().filter(|shared| *shared == text) {
            Some(shared) => run(self.parsed(shared)),
            None => run(&SharedFile::from(tokens_in(&Allocator::default(), self.path(), text))),
        }
    }

    /// The file as `typescript::resolve::with_side_parsed` reads it, `None` when it does not parse cleanly.
    pub fn side(&self) -> Option<&SharedFile<'a>> {
        let text = self.text()?;
        let parsed = self.parsed(text);
        let side = || Side::of(&self.held.allocator, (self.path(), text), parsed);
        match self.side.get_or_init(side) {
            Side::Same => Some(parsed),
            Side::Own(own) => Some(own),
            Side::Unread => None,
        }
    }
}
