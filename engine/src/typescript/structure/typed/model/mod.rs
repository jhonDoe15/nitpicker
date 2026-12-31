//! What the design rules read besides the types: who calls each function, and what stands behind each package.
pub mod published;
pub mod reads;

use super::workspace::importers::PAGE_FILE;
use super::workspace::places::{Places, extension, joined, matching};
use super::workspace::{Package, Workspace, entries::Sources};
use crate::context::calls::callers::{repeated, unread};
use crate::context::calls::{Function, needless, unused};
use crate::context::depth;
use crate::project::design::facts::Facts;
use crate::typescript::calls::{self, Request};
use crate::typescript::context;
use crate::typescript::resolve::Json;
use crate::typescript::sibling_files::text::relative;
use std::collections::{HashMap, HashSet};

/// The fields of a manifest that make a package a library, in one that is built from sources that nothing names.
const LIBRARY_FIELDS: [&str; 4] = ["exports", "types", "typings", "module"];

/// The files of the project as the models read them.
pub struct Model<'m> {
    pub places: &'m Places<'m>,
    pub workspace: &'m Workspace,
    pub sources: &'m Sources,
    /// The files outside the project that may import it.
    pub importers: Vec<String>,
    pub framework_defaults: Vec<String>,
}

fn is_library(package: &Package) -> bool {
    LIBRARY_FIELDS.iter().any(|field| package.manifest.get(field).is_some())
}

fn owned(files: Vec<&str>) -> Vec<String> {
    files.into_iter().map(String::from).collect()
}

impl Model<'_> {
    fn folder(&self, package: &Package) -> String {
        relative(&self.places.root, &package.dir)
    }

    fn packages(&self, files: &[&str]) -> Result<Vec<context::Package>, String> {
        let root = &self.places.root;
        let named = |globs: &[String]| matching(files, globs, |file| joined(root, file)).map(owned);
        let inside = self.workspace.packages.iter().filter_map(|package| {
            let dir = self.folder(package);
            (dir != ".." && !dir.starts_with("../")).then_some((package, dir))
        });
        let read = inside.map(|(package, dir)| {
            let mut entries = named(&self.sources.public(package))?;
            let mut unmapped = false;
            if entries.is_empty() {
                entries = named(&Vec::from_iter(self.sources.default(package)))?;
                unmapped = entries.is_empty() && is_library(package);
            }
            Ok(context::Package {
                name: package.name.clone(),
                dir,
                entries,
                unmapped,
            })
        });
        read.collect()
    }

    /// The files a package names as commands without an ending, which only their first line tells to be code.
    fn commands(&self) -> Vec<String> {
        let named = |package: &Package| -> Vec<String> {
            let files: Vec<&Json> = match package.manifest.get("bin") {
                Some(bin @ Json::Object(_)) => bin.keys().into_iter().filter_map(|key| bin.get(key)).collect(),
                bin => bin.into_iter().collect(),
            };
            (files.into_iter().filter_map(Json::text))
                .filter(|file| extension(file).is_empty())
                .map(|file| relative(&self.places.root, &joined(&package.dir, file)))
                .collect()
        };
        self.workspace.packages.iter().flat_map(named).collect()
    }

    /// Whether a library shows the file to its users, who may call what it exports.
    fn is_shown(&self, file: &str) -> bool {
        let mut packages: Vec<(String, &Package)> = (self.workspace.packages.iter())
            .map(|package| (self.folder(package), package))
            .collect();
        packages.sort_by_key(|(dir, _)| std::cmp::Reverse(dir.encode_utf16().count()));
        let is_owner = |dir: &str| dir.is_empty() || file.strip_prefix(dir).is_some_and(|rest| rest.starts_with('/'));
        let owner = packages.into_iter().find(|(dir, _)| is_owner(dir));
        owner.is_some_and(|(_, package)| {
            let is_private = package.manifest.get("private") == Some(&Json::Bool(true));
            !is_private && (is_library(package) || package.manifest.get("main").is_some())
        })
    }

    fn functions(&self, known: &mut HashMap<String, calls::Read>) -> Result<(Vec<Function>, Vec<String>), String> {
        let layout = &self.places.project().layout;
        let all = self.places.files();
        let files: Vec<&str> = (all.iter().copied()).filter(|file| reads::holds_code(file)).collect();
        if files.is_empty() {
            return Ok((Vec::new(), Vec::new()));
        }
        let called = [&*layout.entry_points, &self.framework_defaults].concat();
        let tests: Vec<String> = (files.iter())
            .filter(|file| reads::is_test(self.places.project(), file))
            .map(ToString::to_string)
            .collect();
        let pages = all
            .iter()
            .filter(|file| PAGE_FILE.is_match(file))
            .map(ToString::to_string);
        let request = Request {
            project: &self.places.project().root,
            packages: self.packages(&files)?,
            tests: tests.clone(),
            entries: owned(matching(&files, &called, |file| file.to_string())?),
            callers: pages
                .chain(self.commands())
                .chain(self.importers.iter().cloned())
                .collect(),
            files: owned(files),
        };
        let read = calls::read_all(&request, known);
        Ok((calls::facts(&request, read).0.functions, tests))
    }

    /// The rows of the rules that need every caller, for the functions of the judged files that no user may call.
    pub fn add_calls(
        &self,
        judged: &HashSet<&str>,
        known: &mut HashMap<String, calls::Read>,
        facts: &mut Facts,
    ) -> Result<(), String> {
        let (functions, tests) = self.functions(known)?;
        let tests: HashSet<&str> = tests.iter().map(String::as_str).collect();
        let is_reported = |file: &str, exported: bool| judged.contains(file) && !(exported && self.is_shown(file));
        facts.unused = unused::results(&functions, &tests);
        facts.unused.retain(|found| is_reported(&found.file, found.exported));
        facts.needless = needless::parameters(&functions, &tests);
        facts.needless.retain(|found| is_reported(&found.file, found.exported));
        facts.steps = repeated::steps(&functions, &tests);
        facts.steps.retain(|found| is_reported(&found.file, found.exported));
        facts.unread = unread::fields(&functions, &tests);
        facts.unread.retain(|found| is_reported(&found.file, found.exported));
        Ok(())
    }

    /// How much stands behind the interface of each package, or of each folder of a project that is one package.
    pub fn depths(
        &self,
        judged: &[&str],
        known: &mut HashMap<String, context::Read>,
    ) -> Result<Vec<depth::Depth>, String> {
        let packages = match self.workspace.packages.len() {
            0 | 1 => Vec::new(),
            _ => self.packages(judged)?,
        };
        let names: Vec<String> = judged.iter().map(ToString::to_string).collect();
        let project = &self.places.project().root;
        let model = context::model(project, context::read_all(project, &names, known), &packages);
        Ok(depth::depths(&model.units, &model.incomplete))
    }
}
