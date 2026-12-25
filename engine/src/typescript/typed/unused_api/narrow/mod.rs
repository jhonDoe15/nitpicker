//! The program of a package's unused API and design checks holds the files of other packages that import it. Only a
//! file that can reach a function or component the check looks at, or a type its members are declared in, changes an
//! answer. This writes a config without the others, which are most of them for a package that many import.
//! The choice is made on names, so it keeps too many files rather than too few.
mod facts;
mod members;
mod modules;
mod text;

use super::Input;
use crate::typescript::typed::global_types::decoded;
use crate::typescript::typed::sources::is_declaration_file;
use crate::typescript::with_parsed;
use facts::{DEFAULT, Facts};
use modules::{Follower, Leads, Modules, stem};
use rayon::prelude::*;
use serde_json::Value;
use std::collections::HashSet;
use std::path::Path;
use text::Loads;

const NARROWED: &str = "narrowed.tsconfig.json";

/// What an outside file has to reach to matter.
#[derive(Default)]
struct Wanted {
    names: HashSet<String>,
    default: bool,
    has_component: bool,
    has_target: bool,
}

impl Wanted {
    fn add(&mut self, name: &str) -> bool {
        if name == DEFAULT { !std::mem::replace(&mut self.default, true) } else { self.names.insert(name.to_string()) }
    }

    fn has(&self, name: &str) -> bool {
        if name == DEFAULT { self.default } else { self.names.contains(name) }
    }

    /// Adds the names under which the file passes on something wanted; whether there were new ones.
    fn follow(&mut self, facts: &Facts) -> bool {
        let mut local: HashSet<&str> = HashSet::new();
        loop {
            let known = local.len();
            for rename in &facts.renames {
                if self.has(&rename.from) || local.contains(rename.from.as_str()) {
                    local.insert(&rename.to);
                }
            }
            if local.len() == known {
                break;
            }
        }
        let leaving: Vec<&str> = facts
            .renames
            .iter()
            .filter(|rename| rename.leaves_file && local.contains(rename.to.as_str()))
            .map(|rename| rename.to.as_str())
            .collect();
        leaving.into_iter().fold(false, |grown, name| self.add(name) || grown)
    }

    fn is_named_in(&self, text: &str) -> bool {
        self.has_target && (text::mentions(text, &self.names) || (self.has_component && text.contains("cloneElement")))
    }
}

/// An outside file by its path, with where the modules it loads without naming anything lead.
struct Outside {
    text: Option<String>,
    folder: String,
    loads: Loads,
}

/// The modules that pass on what the package exports: its own and those of the outside files that are kept.
struct Reached<'r> {
    own: &'r str,
    stems: HashSet<String>,
}

impl Reached<'_> {
    fn holds(&self, stem: &str) -> bool {
        stem == self.own
            || stem.strip_prefix(self.own).is_some_and(|rest| rest.starts_with('/'))
            || self.stems.contains(stem)
    }

    fn holds_one_under(&self, begun: &str) -> bool {
        self.own.starts_with(begun)
            || begun.starts_with(self.own)
            || self.stems.iter().any(|stem| stem.starts_with(begun))
    }

    fn is_loaded(&self, follower: &Follower, folder: &str, name: &str) -> bool {
        match follower.leads(folder, name) {
            Leads::To(stems) => stems.iter().any(|stem| self.holds(stem)),
            Leads::Unknown => true,
        }
    }

    fn is_taken_by(&self, follower: &Follower, file: &Outside, default: bool) -> bool {
        let Outside { folder, loads, .. } = file;
        let defaults = loads.default.iter().filter(|_| default);
        loads.globs
            || loads
                .begun
                .iter()
                .any(|name| follower.begins(folder, name).is_some_and(|begun| self.holds_one_under(&begun)))
            || loads.whole.iter().chain(defaults).any(|name| self.is_loaded(follower, folder, name))
    }
}

fn read(file: &str) -> Option<String> {
    std::fs::read(file).ok().map(|bytes| decoded(&bytes))
}

/// The facts of a file; none when it cannot be parsed.
fn facts_of(file: &str, text: &str, components: bool, modules: &Modules) -> Option<Facts> {
    with_parsed(file, text, |parsed| (!parsed.panicked).then(|| facts::read(parsed, components, modules)))
}

struct Files {
    folder: String,
    own: Vec<String>,
    outside: Vec<String>,
}

/// The files of the package and the others, or none when the config is not one written for these checks.
fn files_of(config: &Value) -> Option<Files> {
    let folder = Path::new(config["extends"].as_str()?).parent().filter(|folder| folder.is_absolute())?;
    let files = config["files"]
        .as_array()?
        .iter()
        .map(|file| file.as_str().map(String::from))
        .collect::<Option<Vec<String>>>()?;
    let (own, outside) = files.into_iter().partition(|file| Path::new(file).starts_with(folder));
    Some(Files { folder: folder.to_str()?.to_string(), own, outside })
}

fn wanted_of(own: &[String], input: &Input, modules: &Modules) -> Option<Wanted> {
    let (mut checked, mut others) = (Vec::new(), Vec::new());
    for file in own.iter().filter(|file| !is_declaration_file(file)) {
        let facts = facts_of(file, &read(file)?, input.react && file.ends_with(".tsx"), modules)?;
        let is_checked = input.files.get(file).is_some_and(|known| known.ownable);
        if is_checked { checked.push(facts) } else { others.push(facts) }
    }
    let has_target = checked.iter().any(|facts| !facts.candidates.is_empty());
    let mut wanted =
        Wanted { has_target, has_component: checked.iter().any(|facts| facts.has_component), ..Wanted::default() };
    let types = members::owner_types(&checked);
    for name in checked.iter().flat_map(|facts| &facts.candidates).chain(&types) {
        wanted.add(name);
    }
    while checked.iter().chain(&others).fold(false, |grown, facts| wanted.follow(facts) || grown) {}
    Some(wanted)
}

fn outside_file(path: &str, modules: &Modules) -> Outside {
    let text = if is_declaration_file(path) { None } else { read(path) };
    let folder = Path::new(path).parent().unwrap_or(Path::new("/")).to_string_lossy().into_owned();
    let loads = text.as_ref().map(|text| Loads::of(text, modules)).unwrap_or_default();
    Outside { text, folder, loads }
}

/// The outside files to keep, by their place in the list.
fn kept(own: &str, outside: &[String], mut wanted: Wanted, modules: &Modules) -> HashSet<usize> {
    let files: Vec<Outside> = outside.par_iter().map(|path| outside_file(path, modules)).collect();
    let mut kept: HashSet<usize> = (0..files.len())
        .filter(|at| files[*at].text.as_ref().is_none_or(|text| text::declares_for_all(text)))
        .collect();
    if !wanted.has_target {
        return kept;
    }
    let follower = Follower::new(modules);
    let mut reached = Reached { own, stems: kept.iter().map(|at| stem(&outside[*at])).collect() };
    let mut parsed: Vec<Facts> = Vec::new();
    let mut unnamed = HashSet::new();
    loop {
        let known = kept.len();
        for at in 0..files.len() {
            let Some(text) = files[at].text.as_ref().filter(|_| !kept.contains(&at)) else { continue };
            let is_named = !unnamed.contains(&at) && wanted.is_named_in(text);
            if is_named || reached.is_taken_by(&follower, &files[at], wanted.default) {
                parsed.extend(facts_of(&outside[at], text, false, modules));
                reached.stems.insert(stem(&outside[at]));
                kept.insert(at);
            } else {
                unnamed.insert(at);
            }
        }
        while parsed.iter().fold(false, |any, facts| wanted.follow(facts) || any) {
            unnamed.clear();
        }
        if kept.len() == known {
            return kept;
        }
    }
}

/// Writes the narrowed config beside the project's own and returns its path, or none when nothing can be left out.
/// Without an input, no check of the call asks who uses the package.
pub fn narrowed(project: &str, input: Option<&Input>) -> Option<String> {
    let mut config: Value = serde_json::from_str(&std::fs::read_to_string(project).ok()?).ok()?;
    let Files { folder, own, outside } = files_of(&config)?;
    if outside.is_empty() {
        return None;
    }
    let modules = Modules::of(&config["compilerOptions"]["paths"]);
    let wanted = match input {
        Some(input) => wanted_of(&own, input, &modules)?,
        None => Wanted::default(),
    };
    let kept = kept(&folder, &outside, wanted, &modules);
    if kept.len() == outside.len() {
        return None;
    }
    let left_out: HashSet<String> =
        outside.into_iter().enumerate().filter(|(at, _)| !kept.contains(at)).map(|(_, file)| file).collect();
    config["files"].as_array_mut()?.retain(|file| !file.as_str().is_some_and(|file| left_out.contains(file)));
    let written = Path::new(project).with_file_name(NARROWED);
    std::fs::write(&written, config.to_string()).ok()?;
    written.to_str().map(String::from)
}

#[cfg(test)]
mod tests;
