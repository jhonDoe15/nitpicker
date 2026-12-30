//! Which entries of an evaluated ESLint config apply to a file, as `@eslint/config-array` decides it.
mod patterns;
#[cfg(test)]
mod tests;

use patterns::{Asked, Pattern, Placed, Tests};
use rustc_hash::FxHashMap;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(untagged)]
enum Files {
    One(Pattern),
    /// Patterns that must all match.
    All(Vec<Pattern>),
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Scope {
    files: Option<Vec<Files>>,
    ignores: Option<Vec<Pattern>>,
    /// Whether the entry holds nothing but `ignores`, which then hold for the whole lint.
    only_ignores: bool,
}

struct Element {
    patterns: Vec<Placed>,
    /// Whether it names every file: it adds to the config of a file that another entry picks.
    is_universal: bool,
}

struct Entry {
    files: Option<Vec<Element>>,
    ignores: Vec<Placed>,
    is_global_ignore: bool,
}

#[derive(PartialEq, Clone, Copy)]
enum Applies {
    No,
    Universally,
    Specifically,
}

pub struct Matching {
    tests: Tests,
    entries: Vec<Entry>,
    ignored_folders: FxHashMap<String, bool>,
}

fn is_outside(path: &str) -> bool {
    path == ".." || path.starts_with("../")
}

fn placed(patterns: &[Pattern], tests: &mut Tests) -> Result<Vec<Placed>, String> {
    patterns.iter().map(|pattern| tests.add(pattern)).collect()
}

fn element(files: &Files, tests: &mut Tests) -> Result<Element, String> {
    let patterns = match files {
        Files::One(pattern) => placed(std::slice::from_ref(pattern), tests)?,
        Files::All(patterns) => placed(patterns, tests)?,
    };
    Ok(Element {
        is_universal: patterns.iter().all(|pattern| pattern.is_universal),
        patterns,
    })
}

fn entry(scope: &Scope, tests: &mut Tests) -> Result<Entry, String> {
    let files = scope.files.as_ref().map(|files| {
        files
            .iter()
            .map(|files| element(files, tests))
            .collect::<Result<_, String>>()
    });
    Ok(Entry {
        files: files.transpose()?,
        ignores: placed(scope.ignores.as_deref().unwrap_or_default(), tests)?,
        is_global_ignore: scope.only_ignores,
    })
}

impl Matching {
    pub fn new<'a>(scopes: impl Iterator<Item = &'a Scope>) -> Result<Matching, String> {
        let mut tests = Tests::default();
        let entries = scopes
            .map(|scope| entry(scope, &mut tests))
            .collect::<Result<_, String>>()?;
        Ok(Matching {
            tests,
            entries,
            ignored_folders: FxHashMap::default(),
        })
    }

    fn is_ignored(&self, ignores: &[Placed], asked: &mut Asked, before: bool) -> Result<bool, String> {
        let mut is_ignored = before;
        for pattern in ignores {
            if is_ignored == pattern.is_negated {
                is_ignored = if is_ignored {
                    !self.tests.flipped(pattern, asked)?
                } else {
                    self.tests.hits(pattern, asked)?
                };
            }
        }
        Ok(is_ignored)
    }

    fn picks(&self, element: &Element, asked: &mut Asked) -> Result<bool, String> {
        for pattern in &element.patterns {
            if !self.tests.hits(pattern, asked)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn applies(&self, entry: &Entry, asked: &mut Asked) -> Result<Applies, String> {
        if entry.is_global_ignore {
            return Ok(Applies::No);
        }
        let picked = match &entry.files {
            None => Applies::Universally,
            Some(elements) => {
                let mut picked = Applies::No;
                for element in elements {
                    let adds = picked == Applies::No || picked == Applies::Universally && !element.is_universal;
                    if adds && self.picks(element, asked)? {
                        picked = if element.is_universal {
                            Applies::Universally
                        } else {
                            Applies::Specifically
                        };
                    }
                }
                picked
            }
        };
        let is_ignored = picked != Applies::No && self.is_ignored(&entry.ignores, asked, false)?;
        Ok(if is_ignored { Applies::No } else { picked })
    }

    fn is_globally_ignored(&self, asked: &mut Asked) -> Result<bool, String> {
        let mut is_ignored = false;
        for entry in self.entries.iter().filter(|entry| entry.is_global_ignore) {
            is_ignored = self.is_ignored(&entry.ignores, asked, is_ignored)?;
        }
        Ok(is_ignored)
    }

    fn is_in_ignored_folder(&mut self, path: &str) -> Result<bool, String> {
        for (slash, _) in path.match_indices('/') {
            let folder = &path[..=slash];
            let is_ignored = match self.ignored_folders.get(folder) {
                Some(is_ignored) => *is_ignored,
                None => {
                    let mut asked = self.tests.asked(folder);
                    let is_ignored = self.is_globally_ignored(&mut asked)?;
                    self.ignored_folders.insert(folder.to_string(), is_ignored);
                    is_ignored
                }
            };
            if is_ignored {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// The entries that apply to a file, by their place in the config; `None` for a file the config leaves out.
    pub fn entries_of(&mut self, path: &str) -> Result<Option<Vec<usize>>, String> {
        if is_outside(path) || self.is_in_ignored_folder(path)? {
            return Ok(None);
        }
        let mut asked = self.tests.asked(path);
        if self.is_globally_ignored(&mut asked)? {
            return Ok(None);
        }
        let (mut applying, mut is_picked) = (Vec::new(), false);
        for (at, entry) in self.entries.iter().enumerate() {
            let applies = self.applies(entry, &mut asked)?;
            is_picked |= applies == Applies::Specifically;
            if applies != Applies::No {
                applying.push(at);
            }
        }
        Ok(is_picked.then_some(applying))
    }
}
