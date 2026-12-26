//! Which handlers belong to which application, and what each application's own files say about validation.
use super::super::settings::Signs;
use crate::typescript::nest::applications::{Calls, Connection, Created};
use crate::typescript::nest::modules::{Members, ModuleFile, members};
use crate::typescript::nest::names::Files;
use crate::typescript::resolve::Modules;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};

/// What one listed file says.
pub struct File {
    pub signs: Signs,
    pub calls: Calls,
    /// It listens, connects its microservices or exports the handler of a function platform.
    pub serves: bool,
}

/// The classes whose handlers an application takes.
pub enum Handlers {
    /// Those its modules name.
    Named(HashSet<(PathBuf, String)>),
    /// Its modules cannot be read: every class but those another application names.
    AllBut(HashSet<(PathBuf, String)>),
}

pub struct Application<'f> {
    pub signs: Signs,
    pub handlers: Handlers,
    pub connections: Vec<(PathBuf, &'f Connection)>,
    /// The file and the call that create it.
    pub file: PathBuf,
    pub created: &'f Created,
}

impl Application<'_> {
    pub fn has(&self, file: &Path, class: &str) -> bool {
        let key = (file.to_path_buf(), class.to_string());
        match &self.handlers {
            Handlers::Named(named) => named.contains(&key),
            Handlers::AllBut(others) => !others.contains(&key),
        }
    }
}

/// The listed files that `start` imports, directly or through others, and itself.
fn imported(start: &Path, files: &BTreeMap<PathBuf, File>) -> BTreeSet<PathBuf> {
    let mut found = BTreeSet::from([start.to_path_buf()]);
    let mut open = vec![start.to_path_buf()];
    while let Some(file) = open.pop() {
        let sources = Modules::shared().sources(&file);
        for target in sources
            .iter()
            .filter_map(|source| Modules::shared().followed(source, &file))
        {
            if files.contains_key(&target) && found.insert(target.clone()) {
                open.push(target);
            }
        }
    }
    found
}

fn application<'f>(
    files: &'f BTreeMap<PathBuf, File>,
    read: &BTreeSet<PathBuf>,
    file: &Path,
    created: &'f Created,
    handlers: Handlers,
) -> Application<'f> {
    let mut signs = Signs::default();
    let mut connections = Vec::new();
    for path in read {
        let found = &files[path];
        signs.add(&found.signs);
        connections.extend(
            found
                .calls
                .connected
                .iter()
                .map(|connection| (path.clone(), connection)),
        );
    }
    Application {
        signs,
        handlers,
        connections,
        file: file.to_path_buf(),
        created,
    }
}

/// The applications whose handlers are judged: the only one that serves, or each of several that do. A script that
/// creates an application without serving it, such as one that writes a schema, is none of them.
pub fn applications(files: &BTreeMap<PathBuf, File>) -> (Vec<Application<'_>>, BTreeSet<PathBuf>) {
    let created: Vec<(&PathBuf, &File, &Created)> = files
        .iter()
        .flat_map(|(path, file)| file.calls.created.iter().map(move |created| (path, file, created)))
        .collect();
    let serving: Vec<_> = created.iter().filter(|(_, file, _)| file.serves).copied().collect();
    let modules = Files::<ModuleFile>::default();
    let only = match (created.as_slice(), serving.as_slice()) {
        ([only], _) | (_, [only]) => Some(*only),
        _ => None,
    };
    let graph = |path: &Path, created: &Created| {
        let root = created.root.as_deref();
        root.map_or_else(
            || Members {
                is_partial: true,
                ..Members::default()
            },
            |root| members(&modules, path, root),
        )
    };
    let found = match only {
        Some((path, _, only)) => {
            let own = graph(path, only);
            let handlers = if own.is_partial {
                let others = created.iter().filter(|(_, _, one)| !std::ptr::eq(*one, only));
                Handlers::AllBut(others.flat_map(|(path, _, one)| graph(path, one).classes).collect())
            } else {
                Handlers::Named(own.classes)
            };
            vec![application(
                files,
                &files.keys().cloned().collect(),
                path,
                only,
                handlers,
            )]
        }
        None => serving
            .into_iter()
            .map(|(path, _, created)| {
                let handlers = Handlers::Named(graph(path, created).classes);
                application(files, &imported(path, files), path, created, handlers)
            })
            .collect(),
    };
    (found, modules.unread())
}
