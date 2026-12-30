//! Whether a file or a dependency is one a rule is about.
use super::links::Step;
use crate::typescript::import_graph::config::patterns::{Pattern, Patterns, with_groups};
use crate::typescript::import_graph::config::rules::{Paths, Rule, To, Via};
use crate::typescript::import_graph::walk::dependencies::Dependency;
use crate::typescript::import_graph::walk::types::Kind;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

/// The kinds of which a dependency should have one: where it is declared, not how it is named.
const PLACES: [&str; 10] = [
    "core",
    "local",
    "localmodule",
    "npm",
    "npm-bundled",
    "npm-dev",
    "npm-no-pkg",
    "npm-optional",
    "npm-peer",
    "npm-unknown",
];

type Answer = Result<bool, String>;

/// Whether `text` fits a pair of patterns whose `$1` and so on stand for `groups`.
pub struct Ends {
    path: Option<Arc<Pattern>>,
    not: Option<Arc<Pattern>>,
}

impl Ends {
    pub fn new(patterns: &Patterns, paths: &Paths, groups: &[String]) -> Ends {
        let pattern = |text: &Option<String>| text.as_ref().map(|text| patterns.of(&with_groups(text, groups)));
        Ends {
            path: pattern(&paths.path),
            not: pattern(&paths.path_not),
        }
    }

    pub fn is_named(&self, text: &str) -> Answer {
        self.path.as_ref().map_or(Ok(true), |path| path.test(text))
    }

    pub fn fits(&self, text: &str) -> Answer {
        Ok(self.is_named(text)? && !self.not.as_ref().map_or(Ok(false), |not| not.test(text))?)
    }
}

/// What the groups of the rule's `from` took of a source.
pub fn groups(patterns: &Patterns, paths: Option<&Paths>, source: &str) -> Result<Vec<String>, String> {
    match paths.and_then(|paths| paths.path.as_ref()) {
        Some(path) => patterns.of(path).groups(source),
        None => Ok(Vec::new()),
    }
}

fn any<T>(items: &[T], test: impl Fn(&T) -> Answer) -> Answer {
    for item in items {
        if test(item)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether the test holds for one of the items, or for all of them.
fn holds<T>(items: &[T], for_all: bool, test: impl Fn(&T) -> Answer) -> Answer {
    if for_all {
        any(items, |item| Ok(!test(item)?)).map(|failed| !failed)
    } else {
        any(items, test)
    }
}

fn share(left: &[Kind], right: &[String]) -> bool {
    left.iter().any(|kind| right.iter().any(|wanted| kind == wanted))
}

/// Whether a cycle leads through what `via` names, with `only` in every step. A `pathNot` takes the place of the
/// answer for `path`, as it does in dependency-cruiser.
fn leads_through(patterns: &Patterns, via: &Via, cycle: &[Step], groups: &[String], only: bool) -> Answer {
    let ends = Ends::new(patterns, &via.paths, groups);
    let mut found = match &ends.path {
        Some(path) => holds(cycle, only, |step| path.test(step.name))?,
        None => true,
    };
    if let Some(not) = &ends.not {
        found = !holds(cycle, !only, |step| not.test(step.name))?;
    }
    if let Some(types) = &via.types {
        found = found && holds(cycle, only, |step| Ok(share(step.dependency_types, types)))?;
    }
    if let Some(types) = &via.types_not {
        found = found && !holds(cycle, !only, |step| Ok(share(step.dependency_types, types)))?;
    }
    Ok(found)
}

/// `path.dirname(path.resolve(file)) + path.sep`.
fn folder(base: &Path, file: &str) -> String {
    let mut whole = PathBuf::new();
    for part in base.join(file).components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                whole.pop();
            }
            part => whole.push(part),
        }
    }
    let folder = whole.parent().unwrap_or(Path::new("/"));
    format!("{}/", folder.display())
}

fn is_ancestor(base: &Path, source: &str, target: &str) -> bool {
    let (source, target) = (folder(base, source), folder(base, target));
    source.starts_with(&target) && source.len() > target.len()
}

fn is_like<T: PartialEq>(wanted: Option<T>, actual: Option<T>) -> bool {
    wanted.is_none() || wanted == actual
}

fn has_properties(to: &To, dependency: &Dependency) -> bool {
    let places = || {
        let kinds = dependency.dependency_types.iter();
        kinds.filter(|kind| PLACES.contains(&kind.as_ref())).count()
    };
    is_like(to.pre_compilation_only, dependency.pre_compilation_only)
        && is_like(to.could_not_resolve, Some(dependency.could_not_resolve))
        && is_like(to.dynamic, Some(dependency.dynamic))
        && is_like(to.exotically_required, Some(dependency.exotically_required))
        && !to.exotic_require
        && to
            .types
            .as_ref()
            .is_none_or(|types| share(&dependency.dependency_types, types))
        && to
            .types_not
            .as_ref()
            .is_none_or(|types| !share(&dependency.dependency_types, types))
        && to.more_than_one_type.is_none_or(|wanted| wanted == (places() > 1))
}

/// A rule about dependencies, ready for those of one module.
pub struct Bound<'r> {
    pub rule: &'r Rule,
    ends: Ends,
    groups: Vec<String>,
}

impl<'r> Bound<'r> {
    /// `None` when the module is none the rule starts at.
    pub fn new(patterns: &Patterns, rule: &'r Rule, source: &str) -> Result<Option<Bound<'r>>, String> {
        if let Some(sources) = rule.sources()
            && !Ends::new(patterns, sources, &[]).fits(source)?
        {
            return Ok(None);
        }
        let groups = groups(patterns, rule.sources(), source)?;
        Ok(Some(Bound {
            rule,
            ends: Ends::new(patterns, &rule.to.paths, &groups),
            groups,
        }))
    }

    /// Whether the rule is about the dependency. `cycle` gives the way back from it, for a rule that asks.
    pub fn is_about<'g>(
        &self,
        (patterns, base): (&Patterns, &Path),
        (source, dependency): (&str, &Dependency),
        cycle: &dyn Fn() -> Vec<Step<'g>>,
    ) -> Answer {
        let to = &self.rule.to;
        if !self.ends.fits(&dependency.resolved)? || !has_properties(to, dependency) {
            return Ok(false);
        }
        if let Some(wanted) = to.ancestor {
            let located = !dependency.core_module && !dependency.could_not_resolve;
            if !located || is_ancestor(base, source, &dependency.resolved) != wanted {
                return Ok(false);
            }
        }
        if to.circular.is_none() && to.via.is_none() && to.via_only.is_none() {
            return Ok(true);
        }
        let cycle = cycle();
        if cycle.is_empty() {
            return Ok(to.circular != Some(true));
        }
        let through = |via: &Option<Via>, only: bool| match via {
            Some(via) => leads_through(patterns, via, &cycle, &self.groups, only),
            None => Ok(true),
        };
        Ok(to.circular != Some(false) && through(&to.via, false)? && through(&to.via_only, true)?)
    }
}

#[cfg(test)]
mod tests {
    use super::is_ancestor;
    use std::path::Path;

    #[test]
    fn a_file_in_a_folder_above_is_an_ancestor() {
        let above = |source: &str, target: &str| is_ancestor(Path::new("/p/q"), source, target);
        assert!(above("src/a/b.ts", "src/c.ts"));
        assert!(above("src/a/b.ts", "../c.ts"));
        assert!(!above("src/a/b.ts", "src/a/c.ts"));
        assert!(!above("src/ab/b.ts", "src/a/c.ts"));
    }
}
