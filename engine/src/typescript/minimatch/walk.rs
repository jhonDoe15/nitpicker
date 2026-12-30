//! The files some globs name, as node's `globSync` finds them. It compares names as minimatch does without `dot`:
//! a name that starts with a dot is only taken by a segment that starts with one. `**` follows no links and enters a
//! hidden folder only where the segment after it takes the folder's name; a segment without a wildcard follows links.
//! A backslash is a slash there, not an escape. Unlike `globSync`, a link to a file that is not there is left out,
//! since every file found here is read.
use super::{Segment, braces, segments_of, tidied};
use crate::project::by_code_units;
use std::fs::{self, DirEntry};
use std::path::Path;

const NOT_ENTERED: &str = "node_modules";

struct Step {
    segment: Segment,
    takes_hidden: bool,
}

impl Step {
    fn matches(&self, name: &str) -> Option<bool> {
        if name.starts_with('.') && !self.takes_hidden {
            return Some(false);
        }
        Some(matches!(self.segment, Segment::AnyDepth) || self.segment.matches(name)?)
    }
}

fn takes_hidden(glob: &str) -> bool {
    let is_group = glob.len() > 1 && glob.starts_with(['?', '*', '+', '@', '!']) && glob[1..].starts_with('(');
    let start = if is_group { &glob[2..] } else { glob };
    start.starts_with('.') || start.starts_with("\\.") || is_group && start.contains("|.")
}

/// A place in one of the globs: the names so far took the steps before `at`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Place {
    glob: usize,
    at: usize,
}

struct Walk<'a> {
    root: &'a Path,
    globs: Vec<Vec<Step>>,
    found: Vec<String>,
}

struct Child<'a> {
    name: &'a str,
    is_folder: bool,
    is_link: bool,
}

fn steps_of(glob: &str) -> Option<Vec<Step>> {
    let hidden = tidied(glob).into_iter().map(takes_hidden);
    Some(
        segments_of(glob)?
            .into_iter()
            .zip(hidden)
            .map(|(segment, takes_hidden)| Step { segment, takes_hidden })
            .collect(),
    )
}

fn is_outside(glob: &str) -> bool {
    glob.starts_with('/') || glob == ".." || glob.starts_with("../")
}

/// Relative paths, sorted as JavaScript sorts text. Nothing outside the root and nothing in a `node_modules` is found.
pub fn files_named(root: &Path, globs: &[String]) -> Result<Vec<String>, String> {
    let texts = globs
        .iter()
        .map(|glob| glob.replace('\\', "/"))
        .flat_map(|glob| braces::expanded(glob.strip_prefix("./").unwrap_or(&glob)));
    let mut texts: Vec<String> = texts.filter(|glob| !is_outside(glob)).collect();
    texts.sort();
    texts.dedup();
    let steps = texts
        .iter()
        .map(|glob| steps_of(glob).ok_or_else(|| format!("The glob {glob} cannot be read")));
    let mut walk = Walk {
        root,
        globs: steps.collect::<Result<_, String>>()?,
        found: Vec::new(),
    };
    let start = (0..walk.globs.len()).map(|glob| Place { glob, at: 0 }).collect();
    walk.folder("", start)
        .ok_or("A glob of the files to lint takes too long")?;
    walk.found.sort_by(|left, right| by_code_units(left, right));
    walk.found.dedup();
    Ok(walk.found)
}

fn below(folder: &str, name: &str) -> String {
    if folder.is_empty() {
        name.to_string()
    } else {
        format!("{folder}/{name}")
    }
}

impl Walk<'_> {
    fn is_last(&self, place: Place) -> bool {
        place.at + 1 == self.globs[place.glob].len()
    }

    fn folder(&mut self, folder: &str, places: Vec<Place>) -> Option<()> {
        let step = |place: &Place| &self.globs[place.glob][place.at].segment;
        if !folder.is_empty()
            && places
                .iter()
                .any(|place| self.is_last(*place) && matches!(step(place), Segment::AnyDepth))
        {
            self.found.push(folder.to_string());
        }
        let step = |place: &Place| &self.globs[place.glob][place.at].segment;
        let texts = places.iter().map(|place| match step(place) {
            Segment::Text(text) => Some(text.clone()),
            _ => None,
        });
        if let Some(mut names) = texts.collect::<Option<Vec<String>>>() {
            names.sort();
            names.dedup();
            return names.iter().try_for_each(|name| {
                let metadata = fs::symlink_metadata(self.root.join(folder).join(name)).ok();
                metadata.map_or(Some(()), |metadata| {
                    self.child(
                        folder,
                        &Child {
                            name,
                            is_folder: metadata.is_dir(),
                            is_link: metadata.is_symlink(),
                        },
                        &places,
                    )
                })
            });
        }
        let entries: Vec<DirEntry> = fs::read_dir(self.root.join(folder))
            .into_iter()
            .flatten()
            .flatten()
            .collect();
        entries.iter().try_for_each(|entry| {
            let name = entry.file_name();
            let kind = entry.file_type().ok();
            self.child(
                folder,
                &Child {
                    name: &name.to_string_lossy(),
                    is_folder: kind.is_some_and(|kind| kind.is_dir()),
                    is_link: kind.is_some_and(|kind| kind.is_symlink()),
                },
                &places,
            )
        })
    }

    fn child(&mut self, folder: &str, child: &Child, places: &[Place]) -> Option<()> {
        let (mut is_found, mut next) = (false, Vec::new());
        for place in places {
            is_found |= self.takes(child, *place, &mut next)?;
        }
        let path = below(folder, child.name);
        if child.name != NOT_ENTERED && !next.is_empty() && self.can_enter(&path, child) {
            next.sort();
            next.dedup();
            self.folder(&path, next)?;
        }
        if is_found && !(child.is_link && self.leads_nowhere(&path)) {
            self.found.push(path);
        }
        Some(())
    }

    fn leads_nowhere(&self, path: &str) -> bool {
        fs::metadata(self.root.join(path)).is_err()
    }

    fn can_enter(&self, path: &str, child: &Child) -> bool {
        child.is_folder || fs::metadata(self.root.join(path)).is_ok_and(|metadata| metadata.is_dir())
    }

    /// Whether a glob ends with this name, and where it goes on below it.
    fn takes(&self, child: &Child, place: Place, next: &mut Vec<Place>) -> Option<bool> {
        let steps = &self.globs[place.glob];
        let step = &steps[place.at];
        let after = |at: usize| Place { at, ..place };
        if !matches!(step.segment, Segment::AnyDepth) {
            let is_taken = step.matches(child.name)?;
            if is_taken && !self.is_last(place) && (child.is_folder || matches!(step.segment, Segment::Text(_))) {
                next.push(after(place.at + 1));
            }
            return Some(is_taken && self.is_last(place));
        }
        let is_taken_next = steps
            .get(place.at + 1)
            .map_or(Some(false), |step| step.matches(child.name))?;
        if child.name == NOT_ENTERED || child.name.starts_with('.') && !is_taken_next {
            return Some(false);
        }
        if child.is_folder {
            next.push(place);
            if is_taken_next && place.at + 2 < steps.len() {
                next.push(after(place.at + 2));
            }
        }
        Some(is_taken_next && place.at + 2 == steps.len() || self.is_last(place) && !child.is_folder)
    }
}
