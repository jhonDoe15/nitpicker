//! What an action leads to: the declarations it mentions, in its own module and through imports, and what they do.
use super::names::{hints_at_check, is_change, is_check, is_privileged};
use super::scan::{Mention, Piece, Scanned, module};
use crate::typescript::context::module::Export;
use crate::typescript::resolve::{Modules, take_unread, with_side_parsed};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const MAX_PIECES: usize = 400;
/// The packages whose own wrappers check nothing by themselves.
const PLAIN_WRAPPERS: [&str; 3] = ["next-safe-action", "zsa", "react"];

#[derive(Default)]
pub struct Graph {
    modules: HashMap<PathBuf, Option<Arc<Scanned>>>,
}

#[derive(Default, Debug)]
pub struct Reach {
    pub check: Option<String>,
    pub hint: bool,
    pub writes: bool,
    pub privileged: bool,
}

/// An exported function of a server action module.
pub struct Action {
    pub file: PathBuf,
    pub name: String,
    /// Its name inside the module.
    pub local: String,
}

enum Target {
    Piece(PathBuf, String),
    Package(String, String),
    Lost,
}

fn is_local(source: &str) -> bool {
    source.starts_with(['.', '/', '~', '#']) || source.starts_with("@/")
}

fn stem(file: &Path) -> String {
    file.file_stem().unwrap_or_default().to_string_lossy().into_owned()
}

impl Graph {
    pub fn module(&mut self, file: &Path) -> Option<Arc<Scanned>> {
        if let Some(known) = self.modules.get(file) {
            return known.clone();
        }
        let text = crate::engine::source::read_text(file);
        let name = file.to_string_lossy().into_owned();
        let read = text.and_then(|text| {
            let read = || with_side_parsed(&name, &text, |parsed| Arc::new(module(parsed, &name)));
            crate::engine::guard::file(super::COMMAND, &name, read).ok().flatten()
        });
        self.modules.insert(file.to_path_buf(), read.clone());
        read
    }

    /// Where a module's exported name is declared.
    fn exported(&mut self, file: &Path, name: &str, depth: usize) -> Target {
        let Some(module) = self.module(file).filter(|_| depth < 8) else {
            return Target::Lost;
        };
        let mut stars = Vec::new();
        for export in &module.exports {
            match export {
                Export::Local { exported, local } if exported == name => {
                    return self.named(
                        file,
                        &module,
                        &Mention {
                            name: local.clone(),
                            member: None,
                            is_called: false,
                        },
                        depth,
                    );
                }
                Export::From {
                    exported: Some(exported),
                    imported,
                    source,
                } if exported == name => {
                    return self.imported(file, source, imported.as_deref(), None, depth);
                }
                Export::From {
                    exported: None, source, ..
                } => stars.push(source.clone()),
                _ => {}
            }
        }
        for source in stars {
            if let found @ Target::Piece(..) = self.imported(file, &source, Some(name), None, depth) {
                return found;
            }
        }
        Target::Lost
    }

    fn imported(
        &mut self,
        file: &Path,
        source: &str,
        name: Option<&str>,
        member: Option<&str>,
        depth: usize,
    ) -> Target {
        let named = name.or(member).unwrap_or("*").to_string();
        take_unread();
        match Modules::shared().followed(source, file) {
            Some(found) => self.exported(&found, &named, depth + 1),
            None if is_local(source) || take_unread().is_some() => Target::Lost,
            None => Target::Package(source.to_string(), named),
        }
    }

    fn named(&mut self, file: &Path, module: &Scanned, mention: &Mention, depth: usize) -> Target {
        if let Some(import) = module.imports.get(&mention.name) {
            return self.imported(
                file,
                &import.source,
                import.name.as_deref(),
                mention.member.as_deref(),
                depth,
            );
        }
        match module.pieces.contains_key(&mention.name) {
            true => Target::Piece(file.to_path_buf(), mention.name.clone()),
            false => Target::Lost,
        }
    }

    /// Everything a declaration of a module leads to, itself included.
    pub fn reach(&mut self, file: &Path, name: &str) -> Reach {
        let mut reach = Reach::default();
        let mut seen: HashSet<(PathBuf, String)> = HashSet::new();
        let mut queue = vec![(file.to_path_buf(), name.to_string())];
        while let Some(at) = queue.pop() {
            if !seen.insert(at.clone()) {
                continue;
            }
            let Some(module) = self.module(&at.0).filter(|_| seen.len() < MAX_PIECES) else {
                reach.hint = true;
                continue;
            };
            let Some(piece) = module.pieces.get(&at.1) else {
                continue;
            };
            reach.add(piece);
            reach.hint |= seen.len() == 1 && piece.is_keyed;
            for mention in &piece.mentions {
                match self.named(&at.0, &module, mention, 0) {
                    Target::Piece(file, name) => queue.push((file, name)),
                    Target::Package(source, name) => reach.package(&source, &name),
                    Target::Lost => {
                        reach.hint |= mention.is_called
                            && module.imports.contains_key(&mention.name)
                            && !mention.member.as_deref().is_some_and(is_change);
                    }
                }
            }
        }
        reach
    }

    /// The declarations that the file imports, under any name and through any barrel.
    pub fn imports(&mut self, file: &Path) -> Vec<(PathBuf, String)> {
        let Some(module) = self.module(file) else {
            return Vec::new();
        };
        let mentions = module.pieces.values().flat_map(|piece| &piece.mentions);
        let members = mentions.filter_map(|mention| Some((mention.name.as_str(), mention.member.as_deref()?)));
        let members: HashSet<(&str, &str)> = members.collect();
        let mut found = Vec::new();
        for (local, import) in &module.imports {
            let whole = members
                .iter()
                .filter(|(name, _)| import.name.is_none() && name == local);
            let names = whole
                .map(|(_, member)| Some(*member))
                .chain(import.name.as_ref().map(|_| None));
            for member in names {
                if let Target::Piece(file, name) =
                    self.imported(file, &import.source, import.name.as_deref(), member, 0)
                {
                    found.push((file, name));
                }
            }
        }
        found
    }

    /// The client passes the database's own rules about who may do what.
    pub fn is_privileged(&mut self, file: &Path, client: &Mention) -> bool {
        let Some(module) = self.module(file) else { return false };
        match self.named(file, &module, client, 0) {
            Target::Piece(file, name) => is_privileged(&name) || self.reach(&file, &name).privileged,
            _ => false,
        }
    }

    /// The exported functions of a server action module.
    pub fn actions(&mut self, file: &Path) -> Vec<Action> {
        let Some(module) = self.module(file).filter(|module| module.has_actions) else {
            return Vec::new();
        };
        let mut found: Vec<Action> = Vec::new();
        for export in &module.exports {
            if let Export::Local { exported, local } = export
                && module.pieces.get(local).is_some_and(|piece| piece.is_function)
                && !found.iter().any(|known| known.local == *local)
            {
                let named = module
                    .pieces
                    .iter()
                    .find(|(name, piece)| *name != "default" && Arc::ptr_eq(piece, &module.pieces[local]));
                let name = match exported.as_str() {
                    "default" => named.map_or_else(|| stem(file), |(name, _)| name.clone()),
                    name => name.to_string(),
                };
                found.push(Action {
                    file: file.to_path_buf(),
                    name,
                    local: local.clone(),
                });
            }
        }
        found
    }
}

impl Reach {
    fn add(&mut self, piece: &Piece) {
        if self.check.is_none() {
            self.check.clone_from(&piece.check);
        }
        self.hint |= piece.hint;
        self.privileged |= piece.privileged;
        self.writes |= !piece.writes.is_empty();
    }

    fn package(&mut self, source: &str, name: &str) {
        let hinted = source == "next/headers" || hints_at_check(source) || hints_at_check(name) || is_check(name, true);
        self.hint |= hinted && !PLAIN_WRAPPERS.contains(&source);
    }
}
