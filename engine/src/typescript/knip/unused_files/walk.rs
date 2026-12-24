//! `walkAndAnalyze` of knip's `ProjectPrincipal` with `analyzeSourceFile` of `graph/build.ts`: breadth first over
//! what each script file names, as the compiler resolves it. A project file is read whole, so the files that its
//! `child_process` calls and shell scripts name become entry files on the way; any other file is only read for the
//! modules it names.
use super::super::files::paths;
use super::super::follow::handle::{Handled, handle};
use super::super::scripts::{ScriptsOrigin, inputs_from_scripts};
use super::super::unused_exports::{Facts, Reading, facts};
use super::{Hand, Tree, accepted, hand, reads_more, resolved_entry};
use crate::typescript::resolve::{Modules, take_unread};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};

/// What knip knows before the walk starts.
pub(super) struct Start<'s> {
    pub entries: &'s BTreeSet<String>,
    pub project: &'s BTreeSet<String>,
    pub skip_exports: &'s BTreeSet<String>,
    pub knex: bool,
    pub entry_exports: bool,
}

/// The files the entry files reach, entry files included, the entry files `added` on the way, and what the project
/// files hold.
pub(super) struct Walked {
    pub reached: HashSet<PathBuf>,
    pub added: BTreeSet<String>,
    pub facts: BTreeMap<PathBuf, Result<Facts, String>>,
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
    let walked = Walked { reached, added: BTreeSet::new(), facts: BTreeMap::new(), unsettled: Vec::new() };
    let mut walk = Walk { tree, manifest, start, queue, named: HashSet::new(), walked };
    let mut index = 0;
    while index < walk.queue.len() {
        let file = walk.queue[index].clone();
        index += 1;
        if accepted(&file.to_string_lossy()) {
            walk.read(&file)?;
        }
    }
    walk.settle()?;
    match take_unread() {
        Some(file) => hand(format!("unread {file}")),
        None => Ok(walk.walked),
    }
}

impl Walk<'_> {
    fn read(&mut self, file: &Path) -> Result<(), Hand> {
        if let Some(reason) = reads_more(file) {
            return hand(format!("{reason} in {}", file.display()));
        }
        let path = file.to_string_lossy();
        let is_added = self.walked.added.contains(path.as_ref());
        if !is_added && !self.start.project.contains(path.as_ref()) {
            self.follow_names(file);
            return Ok(());
        }
        let skip_exports = is_added || self.start.skip_exports.contains(path.as_ref());
        match self.facts_of(file, skip_exports) {
            Ok(found) => {
                self.add_entries(file, &found)?;
                for target in found.internal.keys() {
                    if !found.entries.contains(target) {
                        self.named.insert(target.clone());
                    }
                    self.reach(target.clone());
                }
                self.walked.facts.insert(file.to_path_buf(), Ok(found));
            }
            Err(reason) => {
                if names_scripts(file) {
                    return hand(reason);
                }
                self.follow_names(file);
                self.walked.facts.insert(file.to_path_buf(), Err(reason));
            }
        }
        Ok(())
    }

    fn facts_of(&self, file: &Path, skip_exports: bool) -> Result<Facts, String> {
        facts(file, Reading { skip_exports, knex: self.start.knex }, Modules::shared())
    }

    fn reach(&mut self, file: PathBuf) {
        if self.walked.reached.insert(file.clone()) {
            self.queue.push(file);
        }
    }

    /// `extractSpecifiers`: every module the file names.
    fn follow_names(&mut self, file: &Path) {
        let modules = Modules::shared();
        for target in modules.sources(file).iter().filter_map(|specifier| modules.followed(specifier, file)) {
            self.named.insert(target.clone());
            self.reach(target);
        }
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
    /// they name is resolved from there.
    fn script_entries(&self, file: &Path, scripts: &[String]) -> Result<Vec<String>, Hand> {
        let unread = || vec![format!("a script in {}", file.display())];
        let dir = file.parent().ok_or_else(unread)?;
        let is_monorepo = Path::new(&self.tree.cwd).join("pnpm-workspace.yaml").exists();
        if is_monorepo && scripts.iter().any(|script| script.contains("cwd")) {
            return Err(unread());
        }
        let origin =
            ScriptsOrigin { dir, manifest: self.manifest, containing_file: file.to_string_lossy().into_owned() };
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
        for entry in self.walked.added.clone() {
            let path = PathBuf::from(&entry);
            if !self.named.contains(&path) && !self.start.entries.contains(&entry) {
                continue;
            }
            if !self.start.project.contains(&entry) {
                return hand(format!("{entry} is an entry of a call and imported"));
            }
            if !self.start.skip_exports.contains(&entry) && !self.reads_the_same(&path) {
                self.walked.unsettled.push(format!("exports of {entry}, an entry of a call"));
            }
        }
        Ok(())
    }

    fn reads_the_same(&self, file: &Path) -> bool {
        let (Ok(plain), Ok(skipped)) = (self.facts_of(file, false), self.facts_of(file, true)) else { return false };
        let has_exports = !plain.exports.is_empty() && self.start.entry_exports;
        plain.internal == skipped.internal
            && plain.duplicates.is_empty()
            && plain.export("default").is_none()
            && !has_exports
    }
}

/// Whether a file that is not read whole may name scripts or entry files.
fn names_scripts(file: &Path) -> bool {
    std::fs::read_to_string(file).is_ok_and(|text| text.contains("child_process") || text.contains("$`"))
}
