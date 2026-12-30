//! The globs of a config, each compiled once and asked once per path.
use crate::typescript::minimatch::{Glob, Names};
use rustc_hash::{FxHashMap, FxHashSet};
use serde::Deserialize;

/// One pattern of `files` or `ignores`.
#[derive(Deserialize)]
#[serde(untagged)]
pub enum Pattern {
    Glob(String),
    /// A pattern that is a function: the paths below the root for which node had it answer yes, folders with a slash
    /// at their end.
    Paths {
        paths: FxHashSet<String>,
    },
}

/// A pattern by its place among those of the config.
pub struct Placed {
    at: usize,
    pub is_negated: bool,
    /// Whether it names every file, such as `**`.
    pub is_universal: bool,
}

enum Test {
    Glob { text: String, glob: Glob },
    Paths(FxHashSet<String>),
}

#[derive(Default)]
pub struct Tests {
    tests: Vec<Test>,
    known: FxHashMap<String, usize>,
    /// For each folder, the answers that hold for all paths in it.
    folders: FxHashMap<String, Vec<Option<bool>>>,
}

/// One path and what the patterns of the config said about it so far.
pub struct Asked<'a> {
    path: &'a str,
    names: Names<'a>,
    answers: Vec<Option<bool>>,
}

fn without_current_folder(glob: &str) -> String {
    match (glob.strip_prefix("./"), glob.strip_prefix("!./")) {
        (Some(rest), _) => rest.to_string(),
        (_, Some(rest)) => format!("!{rest}"),
        _ => glob.to_string(),
    }
}

fn is_universal(glob: &str) -> bool {
    glob == "*" || glob.starts_with('!') || glob.ends_with("/*") || glob.ends_with("/**")
}

impl Tests {
    pub fn add(&mut self, pattern: &Pattern) -> Result<Placed, String> {
        let glob = match pattern {
            Pattern::Glob(glob) => without_current_folder(glob),
            Pattern::Paths { paths } => {
                self.tests.push(Test::Paths(paths.clone()));
                return Ok(Placed {
                    at: self.tests.len() - 1,
                    is_negated: false,
                    is_universal: false,
                });
            }
        };
        Ok(Placed {
            is_negated: glob.starts_with('!'),
            is_universal: is_universal(&glob),
            at: self.glob(glob)?,
        })
    }

    fn glob(&mut self, text: String) -> Result<usize, String> {
        if let Some(at) = self.known.get(&text) {
            return Ok(*at);
        }
        let glob = Glob::new(&text).ok_or_else(|| format!("The lint config has a glob that cannot be read: {text}"))?;
        self.known.insert(text.clone(), self.tests.len());
        self.tests.push(Test::Glob { text, glob });
        Ok(self.tests.len() - 1)
    }

    fn answers_in(&self, folder: &str) -> Vec<Option<bool>> {
        let names = Names::of(folder);
        let answers = self.tests.iter().map(|test| match test {
            Test::Glob { glob, .. } if !folder.is_empty() && !glob.can_be_in(&names) => Some(false),
            _ => None,
        });
        answers.collect()
    }

    pub fn asked<'a>(&mut self, path: &'a str) -> Asked<'a> {
        let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
        if !self.folders.contains_key(folder) {
            let answers = self.answers_in(folder);
            self.folders.insert(folder.to_string(), answers);
        }
        Asked {
            path,
            names: Names::of(path),
            answers: self.folders[folder].clone(),
        }
    }

    /// Whether a pattern matches without its leading `!`.
    pub fn flipped(&self, pattern: &Placed, asked: &mut Asked) -> Result<bool, String> {
        if let Some(answer) = asked.answers[pattern.at] {
            return Ok(answer);
        }
        let answer = match &self.tests[pattern.at] {
            Test::Paths(paths) => paths.contains(asked.path),
            Test::Glob { text, glob } => glob
                .matches_flipped(&asked.names)
                .ok_or_else(|| format!("The glob {text} of the lint config takes too long on {}", asked.path))?,
        };
        asked.answers[pattern.at] = Some(answer);
        Ok(answer)
    }

    pub fn hits(&self, pattern: &Placed, asked: &mut Asked) -> Result<bool, String> {
        let flipped = self.flipped(pattern, asked)?;
        Ok(match &self.tests[pattern.at] {
            Test::Paths(_) => flipped,
            Test::Glob { glob, .. } => glob.is_hit(flipped),
        })
    }
}
