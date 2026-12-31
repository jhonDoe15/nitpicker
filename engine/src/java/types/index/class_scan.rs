//! The one read of the class path's class files that an Error Prone call makes: the marks, the guards and the class
//! files' `? super` names come from the same bytes, read on the first ask of any of them.
use super::super::classfile::ParameterNames;
use super::super::guards::GUARDED_BY;
use super::super::model::ClassInfo;
use super::super::super_wildcards;
use super::super::wildcard_names::ClassFileNames;
use super::entries::{Archived, Stored};
use super::noted::{Mentions, Sites, Wanted};
use super::{Marked, TypeIndex, jdk_class, read_bytes};
use rayon::prelude::*;
use std::collections::HashSet;
use std::sync::Arc;

const UNSAFE_WILDCARD: &str = "UnsafeWildcard";

/// What the scan found.
#[derive(Default)]
pub(super) struct ClassScan {
    pub(super) marked: Marked,
    pub(super) guarded: HashSet<String>,
    /// The class files' names for `UnsafeWildcard`; `None` when the scan did not read them.
    pub(super) wildcards: Option<Option<Arc<ClassFileNames>>>,
    /// The class files of the entries the scan covers, read now or for an earlier request.
    pub(super) read: usize,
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

/// The class of a class file, read again where it is not parsed yet.
fn parsed(stored: &Stored, names: ParameterNames) -> Option<&ClassInfo> {
    stored.parse(names, || read_bytes(&stored.origin))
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

    pub(super) fn scan_now(&self, parallel: bool) -> ClassScan {
        let guards = GUARDED_BY.iter().any(|name| self.has(name));
        let wildcards = self.wildcards_wanted();
        let mut scan = ClassScan::default();
        for class in self.classes.own.values() {
            scan.marked.add(class);
            if guards {
                add_guarded(class, &mut scan.guarded);
            }
        }
        let mut placed = Vec::new();
        for (part, jdk, (mentions, sites)) in self.noted(guards, wildcards, parallel) {
            let stands = |at: usize| {
                let (name, stored) = part.at(at);
                name.is_none_or(|name| self.classes.wins(name, stored))
                    .then_some((name, stored))
            };
            for class in mentions
                .marks
                .iter()
                .filter_map(|at| parsed(stands(*at)?.1, self.parameter_names))
            {
                scan.marked.add(class);
            }
            let guarded = mentions.guards.iter().filter(|_| guards).filter_map(|at| stands(*at));
            let guarded = guarded.filter(|(name, _)| name.is_some_and(|name| !jdk_class(name)));
            for class in guarded.filter_map(|(_, stored)| parsed(stored, self.parameter_names)) {
                add_guarded(class, &mut scan.guarded);
            }
            let sites = sites.iter().filter(|(at, _)| stands(*at).is_some());
            placed.extend(sites.flat_map(|(_, placed)| placed.iter().cloned()));
            scan.read += if jdk && !wildcards { 0 } else { part.files() };
        }
        if wildcards {
            scan.wildcards = Some(super_wildcards::names_of_placed(self, placed).map(Arc::new));
        }
        scan
    }

    /// What the entries' class files say. The entries are read at the same time, but the large loose ones one after
    /// another, each in groups; see `Archived::noted`.
    fn noted(&self, guards: bool, wildcards: bool, parallel: bool) -> Vec<(&Archived, bool, (Mentions, Sites))> {
        let read = |(part, jdk): (&'_ Arc<Archived>, bool)| {
            let wanted = Wanted {
                mentions: !jdk || guards,
                wildcards,
                jdk,
            };
            part.noted(wanted, parallel)
        };
        let parts: Vec<(&Arc<Archived>, bool)> = self.classes.parts().collect();
        let (large, others): (Vec<_>, Vec<_>) = parts.into_iter().partition(|(part, _)| part.in_groups());
        let mut noted: Vec<_> = if parallel {
            others.par_iter().map(|one| read(*one)).collect()
        } else {
            others.iter().map(|one| read(*one)).collect()
        };
        noted.extend(large.iter().map(|one| read(*one)));
        let parts = others.into_iter().chain(large);
        parts
            .zip(noted)
            .map(|((part, jdk), noted)| (&**part, jdk, noted))
            .collect()
    }
}
