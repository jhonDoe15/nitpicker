//! The one read of the class path's class files that an Error Prone call makes: the marks, the guards and the class
//! files' `? super` names come from the same bytes, read on the first ask of any of them.
use super::super::guards::GUARDED_BY;
use super::super::model::ClassInfo;
use super::super::super_wildcards::{self, Placed};
use super::super::wildcard_names::ClassFileNames;
use super::entries::Stored;
use super::{Known, Marked, Origin, TypeIndex, archive_key, jdk_class, mentions_guard, mentions_marks, read_bytes};
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

const UNSAFE_WILDCARD: &str = "UnsafeWildcard";

/// Class files outside archives, read in groups of this many.
const LOOSE_GROUP: usize = 256;

/// What the scan found.
#[derive(Default)]
pub(super) struct ClassScan {
    pub(super) marked: Marked,
    pub(super) guarded: HashSet<String>,
    /// The class files' names for `UnsafeWildcard`; `None` when the scan did not read them.
    pub(super) wildcards: Option<Option<Arc<ClassFileNames>>>,
    /// The class files read.
    pub(super) read: usize,
}

/// A class file to read, and which parts look at it.
struct Entry<'a> {
    stored: &'a Stored,
    marks: bool,
    guards: bool,
}

#[derive(Default)]
struct Found<'a> {
    marked: Vec<&'a ClassInfo>,
    guarded: Vec<&'a ClassInfo>,
    placed: Vec<Option<Placed>>,
}

impl<'a> Found<'a> {
    fn merge(mut self, other: Found<'a>) -> Found<'a> {
        self.marked.extend(other.marked);
        self.guarded.extend(other.guarded);
        self.placed.extend(other.placed);
        self
    }
}

/// The entries of one archive go together, since an archive has one reader; class files outside archives, the
/// JDK image's included, go in groups of `LOOSE_GROUP`.
pub(super) fn grouped<T>(items: impl IntoIterator<Item = T>, origin: impl Fn(&T) -> &Origin) -> Vec<Vec<T>> {
    let mut archives: HashMap<usize, Vec<T>> = HashMap::new();
    let mut loose: Vec<T> = Vec::new();
    for item in items {
        match origin(&item) {
            found @ Origin::Archive(..) => {
                archives
                    .entry(archive_key(found).unwrap_or_default())
                    .or_default()
                    .push(item);
            }
            _ => loose.push(item),
        }
    }
    let mut groups: Vec<Vec<T>> = archives.into_values().collect();
    while !loose.is_empty() {
        let rest = loose.split_off(loose.len().saturating_sub(LOOSE_GROUP));
        groups.push(rest);
    }
    groups
}

/// Runs work that reads class files for every file of the run. The first ask comes from a file's checks on a worker of
/// the global pool, which must not steal another file's checks while it waits: those would wait for the same read. So
/// the work runs on a pool of its own, from a thread outside both pools, both with the workers' stack, since the
/// wildcard part walks the signatures of class files. `None` when the thread or the pool cannot start.
pub(super) fn off_pool<T: Send>(work: impl FnOnce() -> T + Send) -> Option<T> {
    let threads = rayon::current_num_threads();
    let stack = crate::engine::guard::STACK;
    std::thread::scope(|scope| {
        let pool = || {
            rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .stack_size(stack)
                .build()
                .ok()
        };
        let builder = std::thread::Builder::new().stack_size(stack);
        let reader = builder.spawn_scoped(scope, move || Some(pool()?.install(work)));
        reader.ok()?.join().ok().flatten()
    })
}

fn add_guarded(class: &ClassInfo, found: &mut HashSet<String>) {
    found.extend(
        class
            .fields
            .iter()
            .filter(|field| !field.guards.is_empty())
            .map(|field| field.name.clone()),
    );
    let methods = class.methods.iter().filter(|method| !method.detail.guards.is_empty());
    found.extend(methods.map(|method| method.name.clone()));
}

/// Reads a class file for what the scan wants of it. What a class file holds is kept with it, so a process that
/// answers several requests reads each class file of an entry once for all of them; see `entries`.
fn visit<'a>(entry: &Entry<'a>, wildcards: bool, found: &mut Found<'a>) {
    let stored = entry.stored;
    let known = (stored.mentions.get().is_some() || !(entry.marks || entry.guards))
        && (stored.placed.get().is_some() || !wildcards);
    let bytes = if known { None } else { read_bytes(&stored.origin) };
    if !known && bytes.is_none() {
        return;
    }
    if wildcards {
        let placed = stored.placed.get_or_init(|| {
            bytes
                .as_deref()
                .map(super_wildcards::class_file_placed)
                .unwrap_or_default()
        });
        found.placed.extend(placed.iter().cloned());
    }
    let (mentions_marks, mentions_guard) = match bytes.as_deref() {
        Some(bytes) if entry.marks || entry.guards => *stored
            .mentions
            .get_or_init(|| (mentions_marks(bytes), mentions_guard(bytes))),
        _ => stored.mentions.get().copied().unwrap_or_default(),
    };
    let marks = entry.marks && mentions_marks;
    let guards = entry.guards && mentions_guard;
    if !(marks || guards) {
        return;
    }
    if let Some(class) = stored.parse(|| bytes.or_else(|| read_bytes(&stored.origin))) {
        if marks {
            found.marked.push(class);
        }
        if guards {
            found.guarded.push(class);
        }
    }
}

fn read_group<'a>(group: &[Entry<'a>], wildcards: bool) -> Found<'a> {
    let mut found = Found::default();
    for entry in group {
        visit(entry, wildcards, &mut found);
    }
    found
}

impl TypeIndex {
    /// Whether `UnsafeWildcard` can ask for the class files' names: the run's Error Prone checks hold it, the manifests
    /// leave it open, and the sources either leave it open or have their own names.
    pub(super) fn wildcards_wanted(&self) -> bool {
        let selected = self
            .errorprone_checks
            .as_ref()
            .is_none_or(|names| names.iter().any(|name| name == UNSAFE_WILDCARD));
        selected && !self.manifest_paths && (!self.source_super_wildcards || self.source_wildcard_names.is_some())
    }

    /// The scan, run on the first ask; see `off_pool`. When the thread or the pool cannot start, the scan runs on the
    /// asking thread alone.
    pub(super) fn class_scan(&self) -> &ClassScan {
        self.scan.get_or_init(|| {
            let started = std::time::Instant::now();
            let scan = off_pool(|| self.scan_now(true)).unwrap_or_else(|| self.scan_now(false));
            eprintln!(
                "class scan: {} class files in {:.0} ms",
                scan.read,
                started.elapsed().as_secs_f64() * 1e3
            );
            scan
        })
    }

    pub(super) fn scan_now<'a>(&'a self, parallel: bool) -> ClassScan {
        let guards = GUARDED_BY.iter().any(|name| self.has(name));
        let wildcards = self.wildcards_wanted();
        let from_jdk = |origin: &Origin| archive_key(origin).is_some_and(|key| self.jdk_archives.contains(&key));
        let mut scan = ClassScan::default();
        let mut entries = Vec::new();
        for (name, slot) in self.classes.iter() {
            match slot {
                Known::Ready(class) => {
                    scan.marked.add(class);
                    if guards {
                        add_guarded(class, &mut scan.guarded);
                    }
                }
                Known::Later(stored) => {
                    let (marks, guards) = (!from_jdk(&stored.origin), guards && !jdk_class(name));
                    let entry = Entry { stored, marks, guards };
                    if wildcards || entry.marks || entry.guards {
                        entries.push(entry);
                    }
                }
            }
        }
        entries.extend(self.versioned.iter().map(|stored| Entry {
            stored,
            marks: true,
            guards: false,
        }));
        scan.read = entries.len();
        let groups = grouped(entries, |entry| &entry.stored.origin);
        let read = |group: &Vec<Entry<'a>>| read_group(group, wildcards);
        let found = match parallel {
            true => groups.par_iter().map(read).reduce(Found::default, Found::merge),
            false => groups.iter().map(read).fold(Found::default(), Found::merge),
        };
        for class in found.marked {
            scan.marked.add(class);
        }
        for class in found.guarded {
            add_guarded(class, &mut scan.guarded);
        }
        if wildcards {
            scan.wildcards = Some(super_wildcards::names_of_placed(self, found.placed).map(Arc::new));
        }
        scan
    }
}
