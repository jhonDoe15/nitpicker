//! `no-unused-public-item` (#4513): a `pub` item of a library that is never published and that nothing in the
//! repository names. rustc's `dead_code` stays quiet about it, because another crate could use it. The rule matches
//! by name over every file of the repository, so any mention outside the item itself, in a comment behind code, a
//! template or another language too, keeps it silent.
mod built;
mod items;
mod kept;
mod names;
#[cfg(test)]
mod tests;

use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::engine::{FileRule, Project};
use crate::rust::crates;
use crate::rust::rules::support::{View, in_test_folder};
use items::Item;
use names::{Names, Wanted, root_of};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub const ID: &str = "no-unused-public-item";
const VENDORED: &[&str] = &["vendor", "vendored", "third_party", "third-party"];

/// The items that may be reported, by the root of their repository, and what was read about each package.
#[derive(Default)]
pub struct UnusedPublicItem {
    items: Mutex<BTreeMap<PathBuf, Vec<Item>>>,
    manifests: kept::Manifests,
}

impl FileRule for UnusedPublicItem {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, file: &SourceFile, _out: &mut Vec<Finding>) {
        if in_test_folder(&file.path)
            || items::left_alone(&file.path, &file.text)
            || !in_private_library(file, &self.manifests)
        {
            return;
        }
        let found = items::of(&View::of(file));
        let folder = Path::new(&file.path).parent().filter(|_| !found.is_empty());
        let root = folder.map(root_of).filter(|root| !is_vendored(root, &file.path));
        if let Some(root) = root {
            self.items.lock().expect("lock").entry(root).or_default().extend(found);
        }
    }

    fn finish(&self, _project: &Project, out: &mut Vec<Finding>) {
        for (root, mut items) in std::mem::take(&mut *self.items.lock().expect("lock")) {
            let wanted = Wanted::new(items.iter().map(|item| item.name.as_str()));
            let Some(names) = Names::of(&root, &wanted) else {
                continue;
            };
            items.retain(|item| names.only_in(item));
            items.sort_by(|left, right| {
                (&left.finding.file, left.finding.line).cmp(&(&right.finding.file, right.finding.line))
            });
            out.extend(items.into_iter().map(|item| item.finding));
        }
    }
}

/// Whether the file is a copy of someone else's code, kept whole in the repository.
fn is_vendored(root: &Path, path: &str) -> bool {
    let path = std::fs::canonicalize(path).unwrap_or_else(|_| PathBuf::from(path));
    let within = path.strip_prefix(root).unwrap_or(&path);
    within.iter().any(|folder| VENDORED.iter().any(|name| folder == *name))
}

/// Whether the file is a module of the library crate of a package that no registry hands on, and nothing around it
/// says to keep dead code.
fn in_private_library(file: &SourceFile, manifests: &kept::Manifests) -> bool {
    let path = crates::normal(Path::new(&file.path));
    let Some(package) = crates::manifest::of(&path).filter(|package| package.private && package.library) else {
        return false;
    };
    let place = package.crates.first().and_then(|library| library.locate(&path));
    place.is_some_and(|place| !kept::around(&package, &place) && !manifests.allow_dead_code(&package))
}
