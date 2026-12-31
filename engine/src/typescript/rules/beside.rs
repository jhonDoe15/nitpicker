//! A second question about the files of a lint: other files, settings and rules, with a report of their own. A file
//! of both is read and parsed once. The answer is the one that a call of its own would give, so the rules here get no
//! types, and a file that the lint did not get through is linted on its own at the end.
use super::on_here::OnHere;
use super::support::{scope::Scopes, view::View};
use super::typed::types::Types;
use super::{Context, Listed, Reported, Rule, Selection, gates, halves, selected, sorted, unparsed};
use crate::typescript::ParsedFile;
use oxc_semantic::Semantic;
use rustc_hash::FxHashMap;
use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Mutex, OnceLock, PoisonError};

struct Beside {
    files: FxHashMap<String, Listed>,
    selection: Selection,
    /// What is known already, by the path of the file.
    found: Mutex<FxHashMap<String, Vec<Reported>>>,
}

static BESIDE: OnceLock<Beside> = OnceLock::new();

/// Has the lint of this process answer for these files too. A process has one such question at most.
pub fn ask(files: Vec<Listed>, names: &[String]) -> Result<(), &'static str> {
    if names.is_empty() {
        return Err("names no rule");
    }
    let selection = selected(Some(names));
    if selection.needs_types {
        return Err("has no types for its rules");
    }
    let files = files.into_iter().map(|file| (file.path.clone(), file)).collect();
    let _ = BESIDE.set(Beside {
        files,
        selection,
        found: Mutex::default(),
    });
    Ok(())
}

impl Beside {
    fn keep(&self, path: &str, findings: Vec<Reported>) {
        let mut found = self.found.lock().unwrap_or_else(PoisonError::into_inner);
        found.insert(path.to_string(), findings);
    }

    fn has(&self, path: &str) -> bool {
        let found = self.found.lock().unwrap_or_else(PoisonError::into_inner);
        found.contains_key(path)
    }
}

/// The rules that are asked about a file of the lint, beside those of the lint itself.
pub struct Waiting {
    beside: &'static Beside,
    file: &'static Listed,
    on_here: Option<OnHere>,
    rules: Vec<Rule>,
}

/// `None` for a file that nobody asks about, that has its answer, or whose text has nothing for the rules.
pub fn waiting(path: &str, present: &gates::Present) -> Option<Waiting> {
    let beside = BESIDE.get()?;
    let file = beside.files.get(path).filter(|_| !beside.has(path))?;
    let Selection { names, rules, .. } = &beside.selection;
    let on_here = OnHere::of(&file.settings, names, rules);
    let rules = on_here.as_ref().map_or(rules, |on_here| &on_here.rules);
    let rules: Vec<Rule> = rules.iter().copied().filter(|rule| present.allows(*rule)).collect();
    if rules.is_empty() {
        beside.keep(path, Vec::new());
        return None;
    }
    Some(Waiting {
        beside,
        file,
        on_here,
        rules,
    })
}

impl Waiting {
    /// Whether the rules read the ESTree-shaped view.
    pub fn needs_view(&self) -> bool {
        self.beside.selection.view
    }

    /// Runs the rules on the parsed file. The compiler's answers are out of their reach meanwhile.
    pub fn run<'a, 's>(
        &'s self,
        (file, semantic): (&'s ParsedFile<'a>, &'s Semantic<'a>),
        estree: Option<(&'s View, &'s Scopes<'a, 's>)>,
        types: &'s RefCell<Types>,
    ) {
        let display = &self.file.display;
        let of_the_lint = types.replace(Types::blind(file.path, file.text));
        let findings = catch_unwind(AssertUnwindSafe(|| {
            let mut context = Context {
                file,
                semantic,
                estree,
                selected: self
                    .on_here
                    .as_ref()
                    .map_or(&self.beside.selection.names[..], |on_here| &on_here.names[..]),
                settings: &self.file.settings,
                types: Some(types),
                display,
                scope: Default::default(),
                findings: Vec::new(),
                refused: None,
            };
            for rule in &self.rules {
                rule(&mut context);
            }
            match context.refused.take() {
                Some(reason) => unparsed(display, "!parse", &reason),
                None => context.findings,
            }
        }));
        types.replace(of_the_lint);
        let Ok(findings) = findings else { return };
        let mut findings = match &self.on_here {
            Some(on_here) => on_here.kept(findings),
            None => findings,
        };
        for reported in &mut findings {
            reported.halves = halves::held(reported, file.halves);
        }
        self.beside.keep(file.path, findings);
    }
}

/// The answer, once the lint is done: what it found on the way, and the findings on the files it did not get through.
pub fn answer() -> Vec<Reported> {
    let Some(beside) = BESIDE.get() else {
        return Vec::new();
    };
    let left = beside.files.values().filter(|file| !beside.has(&file.path));
    let left: Vec<&Listed> = left.collect();
    for file in &left {
        beside.keep(&file.path, Vec::new());
    }
    let (mut findings, _) = beside.selection.untyped(&left, false);
    let found = std::mem::take(&mut *beside.found.lock().unwrap_or_else(PoisonError::into_inner));
    // The project's own rules belong to the lint, and run on every file that is linted.
    findings.retain(|reported| !reported.finding.rule.trim_start_matches('!').starts_with("custom/"));
    findings.extend(found.into_values().flatten());
    sorted(findings)
}

#[cfg(test)]
#[path = "beside_tests.rs"]
mod tests;
