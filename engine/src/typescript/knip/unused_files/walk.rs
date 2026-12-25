//! `walkAndAnalyze` of knip's `ProjectPrincipal` with `analyzeSourceFile` of `graph/build.ts`: breadth first over
//! what each script file names, as the compiler resolves it. A project file is read whole, so the files that its
//! `child_process` calls and shell scripts name become entry files on the way; any other file is only read for the
//! modules it names.
use super::super::files::paths;
use super::super::follow::handle::{Handled, handle};
use super::super::resolve::{Found, Resolver};
use super::super::scripts::{ScriptsOrigin, inputs_from_scripts};
use super::super::unused_exports::{Facts, Reading, facts};
use super::specifiers::specifiers;
use super::{EXTENSIONS, Hand, Tree, accepted, hand, reads_more, resolved_entry};
use crate::typescript::resolve::take_unread;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// What knip knows before the walk starts.
pub(super) struct Start<'s> {
    pub entries: &'s BTreeSet<String>,
    pub project: &'s BTreeSet<String>,
    pub skip_exports: &'s BTreeSet<String>,
    pub resolver: &'s Resolver,
    pub knex: bool,
    pub entry_exports: bool,
}

/// The files the entry files reach, entry files included, the entry files `added` on the way, and what the project
/// files hold.
pub(super) struct Walked {
    pub reached: HashSet<PathBuf>,
    pub added: BTreeSet<String>,
    pub facts: BTreeMap<PathBuf, Facts>,
    pub unsettled: Vec<String>,
}

struct Walk<'w> {
    tree: &'w Tree,
    manifest: &'w Value,
    start: &'w Start<'w>,
    queue: Vec<PathBuf>,
    named: HashSet<PathBuf>,
    walked: Walked,
}

/// A file the engine could not read, or one that names files by glob (`import.meta.glob`, `require.context`), goes
/// back to knip.
pub(super) fn walk(tree: &Tree, manifest: &Value, start: &Start) -> Result<Walked, Hand> {
    take_unread();
    let queue: Vec<PathBuf> = start.entries.iter().map(PathBuf::from).collect();
    let reached = queue.iter().cloned().collect();
    let walked = Walked {
        reached,
        added: BTreeSet::new(),
        facts: BTreeMap::new(),
        unsettled: Vec::new(),
    };
    let mut walk = Walk {
        tree,
        manifest,
        start,
        queue,
        named: HashSet::new(),
        walked,
    };
    let mut index = 0;
    while index < walk.queue.len() {
        let file = walk.queue[index].clone();
        index += 1;
        if accepted(&file.to_string_lossy()) {
            walk.read(&file)?;
        } else if file.file_name().and_then(OsStr::to_str).is_some_and(is_only_ending) {
            return hand(format!("a file without a name: {}", file.display()));
        }
    }
    walk.settle()?;
    match take_unread() {
        Some(file) => hand(format!("unread {file}")),
        None => Ok(walk.walked),
    }
}

/// `.js` or `.ts` as the whole name: no script by `extname`, yet knip reads one that is imported.
fn is_only_ending(name: &str) -> bool {
    name.strip_prefix('.').is_some_and(|rest| EXTENSIONS.contains(&rest))
}

impl Walk<'_> {
    fn read(&mut self, file: &Path) -> Result<(), Hand> {
        if let Some(reason) = reads_more(file) {
            return hand(format!("{reason} in {}", file.display()));
        }
        let path = file.to_string_lossy();
        let is_added = self.walked.added.contains(path.as_ref());
        if !is_added && !self.start.project.contains(path.as_ref()) {
            return self.follow_names(file);
        }
        let skip_exports = is_added || self.start.skip_exports.contains(path.as_ref());
        let found = self.facts_of(file, skip_exports)?;
        self.add_entries(file, &found)?;
        for target in found.internal.keys() {
            if !found.entries.contains(target) {
                self.named.insert(target.clone());
            }
            self.reach(target.clone());
        }
        self.walked.facts.insert(file.to_path_buf(), found);
        Ok(())
    }

    fn facts_of(&self, file: &Path, skip_exports: bool) -> Result<Facts, Hand> {
        facts(
            file,
            Reading {
                skip_exports,
                knex: self.start.knex,
            },
            self.start.resolver,
        )
        .map_err(|reason| vec![reason])
    }

    fn reach(&mut self, file: PathBuf) {
        if self.walked.reached.insert(file.clone()) {
            self.queue.push(file);
        }
    }

    fn follow_names(&mut self, file: &Path) -> Result<(), Hand> {
        let Some(names) = specifiers(file) else {
            return hand(format!(
                "modules named by {}, which is outside the project",
                file.display()
            ));
        };
        for name in names {
            match self.start.resolver.resolve(&name, file) {
                Found::File(target) => {
                    self.named.insert(target.clone());
                    self.reach(target);
                }
                Found::Unsure => return hand(format!("import {name} through the package's own map")),
                Found::Builtin | Found::Package(_) | Found::Nothing => {}
            }
        }
        Ok(())
    }

    /// `addEntryPath` for the files that calls name and the scripts they run lead to.
    fn add_entries(&mut self, file: &Path, found: &Facts) -> Result<(), Hand> {
        let mut entries: Vec<String> = Vec::new();
        for target in found.entries.iter().map(|target| target.to_string_lossy().into_owned()) {
            match self.tree.globber.is_ignored(&target) {
                Some(false) => entries.push(target),
                Some(true) => {}
                None => return hand("gitignore"),
            }
        }
        if !found.scripts.is_empty() {
            entries.extend(self.script_entries(file, &found.scripts)?);
        }
        for entry in entries.into_iter().filter(|entry| accepted(entry)) {
            self.reach(PathBuf::from(&entry));
            self.walked.added.insert(entry);
        }
        Ok(())
    }

    /// The part of `analyzeSourceFile` that reads `file.scripts`: the scripts run in the folder of the file, and what
    /// they name is resolved from there. A script knows a pnpm workspace only from its own folder, so one that changes
    /// folder there goes back.
    fn script_entries(&self, file: &Path, scripts: &[String]) -> Result<Vec<String>, Hand> {
        let unread = || vec![format!("a script in {}", file.display())];
        let dir = file.parent().ok_or_else(unread)?;
        let is_monorepo = Path::new(&self.tree.cwd).join("pnpm-workspace.yaml").exists();
        if is_monorepo && scripts.iter().any(|script| script.contains("cwd")) {
            return Err(unread());
        }
        let origin = ScriptsOrigin {
            dir,
            manifest: self.manifest,
            containing_file: file.to_string_lossy().into_owned(),
        };
        let scripts: Vec<Value> = scripts.iter().map(|script| json!(script)).collect();
        let mut entries = Vec::new();
        for mut input in inputs_from_scripts(&scripts, &origin).ok_or_else(unread)? {
            input["containingFile"] = json!(paths::relative(&self.tree.cwd, &file.to_string_lossy()));
            if input["dir"].is_null() {
                input["dir"] = json!(dir.to_string_lossy());
            }
            match input["type"].as_str() {
                Some("catalog" | "binary") => {}
                Some("config") => match handle(&input, &self.tree.cwd, self.manifest) {
                    Handled::File(found) => entries.push(found),
                    Handled::Nothing => {}
                    Handled::Pending(_) => return Err(unread()),
                },
                _ => entries.extend(resolved_entry(self.tree, self.manifest, &input)?),
            }
        }
        Ok(entries)
    }

    /// knip reads a file once, when the walk comes to it. A file that something else names too may be read before a
    /// call makes it an entry, and then its exports count; the workspace is only answered when that changes nothing.
    fn settle(&mut self) -> Result<(), Hand> {
        for entry in &self.walked.added {
            let path = PathBuf::from(entry);
            if !self.named.contains(&path) && !self.start.entries.contains(entry) {
                continue;
            }
            if !self.start.project.contains(entry) {
                return hand(format!("{entry} is an entry of a call and imported"));
            }
            if self.start.skip_exports.contains(entry) {
                continue;
            }
            let (plain, skipped) = (self.facts_of(&path, false)?, self.facts_of(&path, true)?);
            if plain.names != skipped.names
                || plain.packages != skipped.packages
                || plain.unclassified != skipped.unclassified
            {
                return hand(format!("packages of {entry}, an entry of a call"));
            }
            let has_exports = !plain.exports.is_empty() && self.start.entry_exports;
            let is_same = plain.internal == skipped.internal
                && plain.duplicates.is_empty()
                && plain.export("default").is_none()
                && !has_exports;
            if !is_same {
                self.walked
                    .unsettled
                    .push(format!("exports of {entry}, an entry of a call"));
            }
        }
        Ok(())
    }
}
