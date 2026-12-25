//! What the bytes of the class files of one entry say, for the class scan. It does not depend on the request, so it is
//! kept with the entry and every class file is read once, whatever number of requests name the entry.
use super::super::super_wildcards::{self, Placed};
use super::entries::{Archived, Stored};
use super::{Origin, jdk_class, read_bytes};
use memchr::memmem::Finder;
use rayon::prelude::*;
use std::sync::{Arc, LazyLock};

/// Class files outside archives, read in groups of this many.
const LOOSE_GROUP: usize = 256;

/// Class files of an entry by position: its classes, then its versioned class files.
type Positions = Arc<[usize]>;

/// The class files that mention a marking annotation, and those that mention `GuardedBy`.
#[derive(Clone, Default)]
pub(super) struct Mentions {
    pub(super) marks: Positions,
    pub(super) guards: Positions,
}

/// The `? super` sites of the class files that have any; see `super_wildcards::class_file_placed`.
pub(super) type Sites = Arc<[(usize, Vec<Option<Placed>>)]>;

/// What the scan wants to know of an entry.
#[derive(Clone, Copy)]
pub(super) struct Wanted {
    pub(super) mentions: bool,
    pub(super) wildcards: bool,
    /// The entry is the JDK's: the marks are not looked for, nor are guards in its own packages.
    pub(super) jdk: bool,
}

#[derive(Default)]
pub(super) struct Noted {
    mentions: Option<Mentions>,
    placed: Option<Sites>,
}

#[derive(Default)]
struct Read {
    marks: Vec<usize>,
    guards: Vec<usize>,
    placed: Vec<(usize, Vec<Option<Placed>>)>,
}

impl Read {
    fn merge(mut self, other: Read) -> Read {
        self.marks.extend(other.marks);
        self.guards.extend(other.guards);
        self.placed.extend(other.placed);
        self
    }
}

/// Whether the bytes hold `InlineMe;`, `RestrictedApi;`, `/Immutable;` or `/ImmutableTypeParameter;`, the end of a
/// descriptor of such an annotation.
pub(super) fn mentions_marks(bytes: &[u8]) -> bool {
    static MARKS: LazyLock<[Finder<'static>; 4]> =
        LazyLock::new(|| ["InlineMe;", "RestrictedApi;", "/Immutable;", "/ImmutableTypeParameter;"].map(Finder::new));
    MARKS.iter().any(|mark| mark.find(bytes).is_some())
}

/// Whether a class file may hold a `@GuardedBy` annotation of one of the kinds Error Prone reads.
pub(super) fn mentions_guard(bytes: &[u8]) -> bool {
    static GUARD: LazyLock<Finder<'static>> = LazyLock::new(|| Finder::new("GuardedBy;"));
    GUARD.find(bytes).is_some()
}

impl Archived {
    /// The class file at a position, with its name unless it is a versioned one.
    pub(super) fn at(&self, position: usize) -> (Option<&Arc<str>>, &Arc<Stored>) {
        match self.classes.get(position) {
            Some((name, stored)) => (Some(name), stored),
            None => (None, &self.versioned[position - self.classes.len()]),
        }
    }

    pub(super) fn files(&self) -> usize {
        self.classes.len() + self.versioned.len()
    }

    /// Whether the class files can be read at the same time; an archive has one reader.
    pub(super) fn loose(&self) -> bool {
        let first = self.classes.first();
        first.is_some_and(|(_, stored)| !matches!(stored.origin, Origin::Archive(..)))
    }

    /// What is wanted of the entry, read now where no request asked before. Another request that asks for the same
    /// waits. With `parallel` a loose entry is read in groups: only outside other parallel work, since a worker that
    /// waits here for a group could otherwise take up work that waits for this entry.
    pub(super) fn noted(&self, wanted: Wanted, parallel: bool) -> (Mentions, Sites) {
        let kept = &self.noted[usize::from(wanted.jdk)];
        let mut noted = kept.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let missing = Wanted {
            mentions: wanted.mentions && noted.mentions.is_none(),
            wildcards: wanted.wildcards && noted.placed.is_none(),
            ..wanted
        };
        if missing.mentions || missing.wildcards {
            let read = self.read(missing, parallel && self.loose());
            if missing.mentions {
                noted.mentions = Some(Mentions {
                    marks: read.marks.into(),
                    guards: read.guards.into(),
                });
            }
            if missing.wildcards {
                noted.placed = Some(read.placed.into());
            }
        }
        (
            noted.mentions.clone().filter(|_| wanted.mentions).unwrap_or_default(),
            noted.placed.clone().filter(|_| wanted.wildcards).unwrap_or_default(),
        )
    }

    fn read(&self, wanted: Wanted, parallel: bool) -> Read {
        let positions: Vec<usize> = (0..self.files()).collect();
        let group = |group: &[usize]| {
            let mut found = Read::default();
            group.iter().for_each(|at| self.visit(*at, wanted, &mut found));
            found
        };
        match parallel {
            true => positions
                .par_chunks(LOOSE_GROUP)
                .map(group)
                .reduce(Read::default, Read::merge),
            false => group(&positions),
        }
    }

    fn visit(&self, at: usize, wanted: Wanted, found: &mut Read) {
        let (name, stored) = self.at(at);
        let mentions = wanted.mentions && !(wanted.jdk && name.is_none_or(|name| jdk_class(name)));
        if !mentions && !wanted.wildcards {
            return;
        }
        let Some(bytes) = read_bytes(&stored.origin) else {
            return;
        };
        if wanted.wildcards {
            let placed = super_wildcards::class_file_placed(&bytes);
            if !placed.is_empty() {
                found.placed.push((at, placed));
            }
        }
        if !mentions {
            return;
        }
        let marks = !wanted.jdk && mentions_marks(&bytes);
        let guards = mentions_guard(&bytes);
        if marks {
            found.marks.push(at);
        }
        if guards {
            found.guards.push(at);
        }
        if marks || guards {
            stored.parse(|| Some(bytes));
        }
    }
}
