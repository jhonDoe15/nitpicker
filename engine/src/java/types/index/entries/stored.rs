//! One class file of an entry, parsed once for each way its parameters are named.
use super::super::super::classfile::{self, ParameterNames};
use super::super::super::model::ClassInfo;
use super::super::Origin;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

/// A class file of an entry, with what was learned from its bytes. Shared by every request whose class path names
/// the entry: the class file's bytes do not depend on the request, and the names of its parameters only on
/// `ParameterNames`. Most classes listed are never read, so what reading fills in is made on the first read.
pub(in super::super) struct Stored {
    pub(in super::super) origin: Origin,
    parsed: OnceLock<Box<Parsed>>,
}

#[derive(Default)]
struct Parsed {
    /// By `ParameterNames`.
    classes: [OnceLock<Option<Box<ClassInfo>>>; 2],
    /// The size of the class file, once for each time it was parsed, for the bytes the store holds.
    read: AtomicUsize,
}

/// The class files the process has parsed, and their bytes.
static PARSED: (AtomicU64, AtomicU64) = (AtomicU64::new(0), AtomicU64::new(0));

impl Stored {
    pub(in super::super) fn new(origin: Origin) -> Stored {
        Stored {
            origin,
            parsed: OnceLock::new(),
        }
    }

    /// A class that needs no parsing.
    #[cfg(test)]
    pub(in super::super) fn known(class: &ClassInfo) -> Stored {
        let stored = Stored::new(Origin::File(std::path::PathBuf::new().into()));
        for slot in &stored.parsed.get_or_init(Default::default).classes {
            slot.set(Some(Box::new(class.clone()))).expect("not parsed yet");
        }
        stored
    }

    /// The class parsed from the bytes `bytes` gives, the first time it is asked for with these names.
    pub(in super::super) fn parse(
        &self,
        names: ParameterNames,
        bytes: impl FnOnce() -> Option<Vec<u8>>,
    ) -> Option<&ClassInfo> {
        let parsed = self.parsed.get_or_init(Default::default);
        let parse = || {
            let bytes = bytes()?;
            parsed.read.fetch_add(bytes.len(), Ordering::Relaxed);
            PARSED.0.fetch_add(1, Ordering::Relaxed);
            PARSED.1.fetch_add(bytes.len() as u64, Ordering::Relaxed);
            classfile::parse(&bytes, names).map(Box::new)
        };
        parsed.classes[names as usize].get_or_init(parse).as_deref()
    }

    /// About what the class takes in memory: its name and slot, and its decoded classes once parsed. What the scan
    /// noted is left out: a few positions per entry.
    pub(super) fn held(&self, name: &str) -> u64 {
        let read = self
            .parsed
            .get()
            .map_or(0, |parsed| parsed.read.load(Ordering::Relaxed));
        (name.len() + SLOT) as u64 + DECODED * read as u64
    }
}

/// About what a listed class takes before it is parsed, in bytes, its places in the look-ups by name included.
const SLOT: usize = 120;
/// About how many times its class file a decoded class takes.
const DECODED: u64 = 4;

/// The class files the process has parsed and their bytes, so far.
pub fn parsed() -> (u64, u64) {
    (PARSED.0.load(Ordering::Relaxed), PARSED.1.load(Ordering::Relaxed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_listed_class_takes_no_room_for_what_is_not_parsed_yet() {
        assert!(std::mem::size_of::<Stored>() <= 40, "{}", std::mem::size_of::<Stored>());
    }

    #[test]
    fn a_class_is_kept_once_for_each_way_its_parameters_are_named() {
        let file = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/errorprone-processors-classes/shapes/Point.class"
        );
        let stored = Stored::new(Origin::File(std::path::PathBuf::from(file).into()));
        let read = || std::fs::read(file).ok();
        let names = |names| {
            let class = stored.parse(names, read).expect("a class");
            let methods = class.methods.iter();
            methods.flat_map(|method| method.names.clone()).collect::<Vec<String>>()
        };
        let empty = stored.held("");
        let written = names(ParameterNames::Written);
        let once = stored.held("") - empty;
        let synthetic = names(ParameterNames::Synthetic);
        assert!(written.iter().any(|name| !name.starts_with("arg")), "{written:?}");
        assert!(synthetic.iter().all(|name| name.starts_with("arg")) && !synthetic.is_empty());
        assert_eq!(stored.held("") - empty, 2 * once);
        assert_eq!(names(ParameterNames::Written), written);
        assert_eq!(stored.held("") - empty, 2 * once);
    }
}
