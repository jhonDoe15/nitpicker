//! What a path in a file names, as rustc's name resolution would place it: through the scopes around it (blocks,
//! inline modules, the file), the module tree of its crate (`crate::`, `self::`, `super::`), `use` and `extern
//! crate` names, glob imports of workspace modules and of well-known preludes, `pub use` re-exports inside the
//! workspace, the crates the manifest declares (renames followed), and the implicit prelude of the edition.
//!
//! Three answers: a place, "not here" (a module that is fully known lacks the name), and unknown (a glob whose
//! members cannot be read, a cycle, a module outside the tree). Only a place reaches a rule; the other two are `None`.
use super::manifest::{self, Dependency, Package};
use super::scope::{self, EXTERN, Scope};
use super::{DEPTH, normal};
use crate::engine::source::{SourceFile, parent};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use tree_sitter::Node;

mod graph;
mod items;
mod locals;
mod memo;
mod written;

pub use graph::Import;
pub(in crate::rust) use items::{Site, folded};
pub(in crate::rust) use locals::bindings;

/// Crates every crate can name without a manifest entry.
const BUILT_IN_CRATES: &[&str] = &["std", "core", "alloc", "proc_macro"];
const CRATE: &str = "crate";
const SELF: &str = "self";
const SUPER: &str = "super";
/// The edition assumed for a file no manifest covers.
const LATEST_EDITION: u16 = 2021;
const FIRST_EDITION: u16 = 2015;

/// A crate of the workspace: a package and the index of one of its crates.
#[derive(Clone)]
struct Home {
    package: Arc<Package>,
    root: usize,
}

impl Home {
    fn same(&self, other: &Home) -> bool {
        self.root == other.root && Arc::ptr_eq(&self.package, &other.package)
    }
}

/// What a name stands for: a path inside a crate of the workspace, or a path of a crate outside it.
#[derive(Clone)]
struct Place {
    home: Option<Home>,
    path: Vec<String>,
}

impl Place {
    fn outside(path: &str) -> Place {
        Place {
            home: None,
            path: path.split("::").map(str::to_string).collect(),
        }
    }

    fn child(&self, segment: &str) -> Place {
        let mut path = self.path.clone();
        path.push(segment.to_string());
        Place {
            home: self.home.clone(),
            path,
        }
    }

    /// The canonical path: a workspace crate's paths start with its crate name.
    fn render(&self) -> String {
        let mut parts: Vec<String> = self.home.iter().map(|home| home.package.crate_name()).collect();
        parts.extend(self.path.iter().cloned());
        parts.join("::")
    }
}

#[derive(Clone)]
enum Lookup {
    Found(Place),
    Absent,
    Unknown,
}

/// Where a lookup starts: a scope of the checked file (a block, inline module or the file), or a module of a crate
/// of the workspace read from disk.
#[derive(Clone)]
enum Position<'f> {
    Lexical(Node<'f>),
    Module(Home, Vec<String>),
}

/// What a model keeps between the lookups of one file: the scopes it has read and the globs it has resolved. The keys
/// are the places of the nodes (their bytes and kind), so a cache is valid for one text under one path. The rules that
/// check a file share one through `rules::crates`.
#[derive(Default)]
pub(in crate::rust) struct Cache {
    scopes: RefCell<HashMap<(usize, usize, u16), Arc<Scope>>>,
    /// The module each (scope, glob path) names, `None` when unknown: a glob is resolved once per file, however
    /// many names are looked up through it.
    targets: RefCell<HashMap<(String, String), Option<Place>>>,
    lasting: RefCell<memo::Lasting>,
}

/// The crate model as one file sees it. Make one per file and ask it about any node of that file.
pub struct Model<'f> {
    file: &'f SourceFile,
    package: Option<Arc<Package>>,
    /// The crate whose module tree reaches the file, and the file's module path in it.
    home: Option<(Home, Vec<String>)>,
    cache: Rc<Cache>,
    /// The (scope, name) lookups under way, so a cycle of globs or re-exports ends as unknown.
    trail: RefCell<memo::Trail>,
}

impl<'f> Model<'f> {
    pub fn of(file: &'f SourceFile) -> Model<'f> {
        Model::with_cache(file, Rc::default())
    }

    /// A model that keeps its lookups in `cache`, which must come from a parse of the same text under the same path.
    pub(in crate::rust) fn with_cache(file: &'f SourceFile, cache: Rc<Cache>) -> Model<'f> {
        let path = normal(Path::new(&file.path));
        let package = manifest::of(&path);
        Model::in_package(file, package, cache)
    }

    fn in_package(file: &'f SourceFile, package: Option<Arc<Package>>, cache: Rc<Cache>) -> Model<'f> {
        let path = normal(Path::new(&file.path));
        let home = package.as_ref().and_then(|found| {
            found.home_of(&path).map(|(root, module)| {
                (
                    Home {
                        package: found.clone(),
                        root,
                    },
                    module,
                )
            })
        });
        Model {
            file,
            package,
            home,
            cache,
            trail: RefCell::default(),
        }
    }

    /// The canonical path a path node names (`tokio::sync::Mutex::lock`, `std::thread::sleep`): the node may be a
    /// path, an identifier, a type, a call (its function) or a macro call (its name). `None` when it names a local
    /// variable, `Self`, a method of a value, or anything the model cannot place.
    pub fn resolve(&self, node: Node<'f>) -> Option<String> {
        let written = match node.kind() {
            "call_expression" => node.child_by_field_name("function"),
            "macro_invocation" => node.child_by_field_name("macro"),
            _ => None,
        };
        self.resolve_written(node, self.file.text_of(written.unwrap_or(node)))
    }

    /// A dependency of the file's package, by the name its code uses (`-` or `_`) or by its package name.
    pub fn dependency(&self, name: &str) -> Option<&Dependency> {
        let package = self.package.as_deref()?;
        package
            .dependencies
            .get(&name.replace('-', "_"))
            .or_else(|| package.dependencies.values().find(|found| found.package == name))
    }

    /// Whether the package names more than one dependency for `package`, such as two versions of it under two names.
    pub fn depends_on_many(&self, package: &str) -> bool {
        self.package
            .as_deref()
            .is_some_and(|found| found.dependencies.values().filter(|one| one.package == package).count() > 1)
    }

    fn package_at(&self, here: &Position<'f>) -> Option<Arc<Package>> {
        match here {
            Position::Lexical(_) => self.package.clone(),
            Position::Module(home, _) => Some(home.package.clone()),
        }
    }

    fn edition_at(&self, here: &Position<'f>) -> u16 {
        self.package_at(here)
            .map_or(LATEST_EDITION, |found| found.edition.parse().unwrap_or(FIRST_EDITION))
    }

    /// The crate and module path of a position; `None` for a file outside every module tree.
    fn module_path(&self, here: &Position<'f>) -> Option<(Home, Vec<String>)> {
        let node = match here {
            Position::Module(home, path) => return Some((home.clone(), path.clone())),
            Position::Lexical(node) => *node,
        };
        let (home, module) = self.home.clone()?;
        let mut inline = Vec::new();
        let mut at = Some(node);
        while let Some(inner) = at {
            if let Some(name) = inner.child_by_field_name("name").filter(|_| inner.kind() == "mod_item") {
                inline.push(scope::plain(self.file.text_of(name)));
            }
            at = parent(inner);
        }
        inline.reverse();
        Some((home, module.into_iter().chain(inline).collect()))
    }

    fn scope_at(&self, here: &Position<'f>) -> Option<Arc<Scope>> {
        match here {
            Position::Lexical(node) => Some(self.lexical(*node)),
            Position::Module(home, path)
                if self
                    .home
                    .as_ref()
                    .is_some_and(|(own, module)| own.same(home) && module == path) =>
            {
                Some(self.lexical(self.file.tree.root_node()))
            }
            Position::Module(home, path) => home
                .package
                .crates
                .get(home.root)?
                .module(path)
                .map(|module| module.scope.clone()),
        }
    }

    fn lexical(&self, holder: Node<'f>) -> Arc<Scope> {
        let mut known = self.cache.scopes.borrow_mut();
        known
            .entry(cache_key(holder))
            .or_insert_with(|| Arc::new(scope::of(self.file, holder)))
            .clone()
    }

    /// The scope a position climbs to next: the next block or module around a block; nothing past a module.
    fn outer(&self, here: &Position<'f>) -> Option<Position<'f>> {
        match here {
            Position::Lexical(node) if !module_holder(*node) => holder(parent(*node)?).map(Position::Lexical),
            _ => None,
        }
    }

    /// A name from a position: each scope out to the module, then the crates and the prelude.
    fn lookup(&self, here: &Position<'f>, name: &str, depth: usize) -> Lookup {
        let mut at = Some(here.clone());
        while let Some(position) = at {
            match self.in_scope(&position, name, depth) {
                Lookup::Absent => at = self.outer(&position),
                found => return found,
            }
        }
        self.outside(here, name)
    }

    /// A name in one scope only: its items, its imports, then its globs.
    fn in_scope(&self, here: &Position<'f>, name: &str, depth: usize) -> Lookup {
        let key = (self.key(here), name.to_string());
        let known = self.trail.borrow_mut().known(&self.cache.lasting.borrow(), &key, depth);
        if let Some(known) = known {
            return known;
        }
        let mark = self.trail.borrow_mut().enter(&key, depth);
        let found = self
            .scope_at(here)
            .map_or(Lookup::Unknown, |scope| self.in_scope_of(here, &scope, name, depth));
        self.trail
            .borrow_mut()
            .leave(&mut self.cache.lasting.borrow_mut(), key, depth, mark, &found);
        found
    }

    fn in_scope_of(&self, here: &Position<'f>, scope: &Scope, name: &str, depth: usize) -> Lookup {
        if scope.items.contains(name) {
            return self.module_path(here).map_or(Lookup::Unknown, |(home, path)| {
                Lookup::Found(Place { home: Some(home), path }.child(name))
            });
        }
        if let Some(path) = scope.imports.get(name) {
            return self.path_from(here, path, depth + 1, Some(name));
        }
        let mut unknown = false;
        for glob in &scope.globs {
            match self.glob(here, glob, name, depth + 1) {
                Lookup::Found(place) => return Lookup::Found(place),
                Lookup::Unknown => unknown = true,
                Lookup::Absent => {}
            }
        }
        if unknown { Lookup::Unknown } else { Lookup::Absent }
    }

    fn key(&self, here: &Position<'f>) -> String {
        match here {
            Position::Lexical(node) => {
                let (start, end, kind) = cache_key(*node);
                format!("@{start}:{end}:{kind}")
            }
            Position::Module(home, path) => {
                format!("{}#{}#{}", home.package.directory.display(), home.root, path.join("::"))
            }
        }
    }

    /// The module a glob imports from, resolved once per scope and glob.
    fn target(&self, here: &Position<'f>, glob: &[String], depth: usize) -> Option<Place> {
        let key = (self.key(here), glob.join("::"));
        let known = self.cache.targets.borrow().get(&key).cloned();
        if let Some(known) = known {
            return known;
        }
        let found = match self.path_from(here, glob, depth + 1, Some(GLOB_IMPORT)) {
            Lookup::Found(target) => Some(target),
            _ => None,
        };
        self.cache.targets.borrow_mut().insert(key, found.clone());
        found
    }

    /// A name in a glob's module: the members of a well-known prelude, or the names of a workspace module.
    fn glob(&self, here: &Position<'f>, glob: &[String], name: &str, depth: usize) -> Lookup {
        let Some(target) = self.target(here, glob, depth) else {
            return Lookup::Unknown;
        };
        if let Some(members) = scope::known_glob(&target.render()) {
            return members
                .iter()
                .find(|(member, _)| *member == name)
                .map_or(Lookup::Absent, |(_, path)| Lookup::Found(Place::outside(path)));
        }
        match target.home {
            Some(home) => self.in_scope(&Position::Module(home, target.path), name, depth + 1),
            None => Lookup::Unknown,
        }
    }

    /// A path from a position. `imported` is the name a `use` binds to it (`*` for a glob), `None` for a path in
    /// code: a `use` path's first segment that no scope holds is a crate (2018 and later), and a 2015 `use` path
    /// starts at the crate root.
    fn path_from(&self, here: &Position<'f>, path: &[String], depth: usize, imported: Option<&str>) -> Lookup {
        let Some((first, rest)) = path.split_first() else {
            return Lookup::Unknown;
        };
        match first.as_str() {
            EXTERN => match rest.split_first() {
                Some((name, rest)) => self.walk(self.external(here, name), rest, depth),
                None => Lookup::Unknown,
            },
            CRATE | SELF | SUPER => self.relative(here, path, depth),
            _ if imported == Some(first.as_str()) && rest.is_empty() => self.outside(here, first),
            _ if imported.is_some() && self.edition_at(here) == FIRST_EDITION => {
                self.from_root(here, first, rest, depth)
            }
            _ => match self.lookup(here, first, depth + 1) {
                Lookup::Found(base) => self.walk(base, rest, depth),
                Lookup::Absent if imported.is_some() => self.walk(self.external(here, first), rest, depth),
                Lookup::Unknown if imported.is_some() => match self.outside(here, first) {
                    Lookup::Found(base) => self.walk(base, rest, depth),
                    _ => Lookup::Unknown,
                },
                other => other,
            },
        }
    }

    /// A 2015 `use` path: its first segment is an item or `extern crate` of the crate root, else a crate.
    fn from_root(&self, here: &Position<'f>, first: &str, rest: &[String], depth: usize) -> Lookup {
        let found = match self.module_path(here) {
            Some((home, _)) => self.in_scope(&Position::Module(home, Vec::new()), first, depth + 1),
            None => Lookup::Absent,
        };
        match found {
            Lookup::Found(base) => self.walk(base, rest, depth),
            Lookup::Absent => self.walk(self.external(here, first), rest, depth),
            Lookup::Unknown => Lookup::Unknown,
        }
    }

    /// A path that starts with `crate`, `self` or `super` (any number of them).
    fn relative(&self, here: &Position<'f>, path: &[String], depth: usize) -> Lookup {
        let Some((home, mut module)) = self.module_path(here) else {
            return Lookup::Unknown;
        };
        let mut rest = path;
        if rest.first().is_some_and(|segment| segment == CRATE) {
            module.clear();
            rest = &rest[1..];
        } else if rest.first().is_some_and(|segment| segment == SELF) {
            rest = &rest[1..];
        }
        while rest.first().is_some_and(|segment| segment == SUPER) {
            if module.pop().is_none() {
                return Lookup::Unknown;
            }
            rest = &rest[1..];
        }
        self.walk(
            Place {
                home: Some(home),
                path: module,
            },
            rest,
            depth,
        )
    }

    /// The rest of a path from where its first segment led: through the modules of workspace crates, re-exports
    /// followed; past an item or out of the workspace the segments are kept as written.
    fn walk(&self, base: Place, rest: &[String], depth: usize) -> Lookup {
        let mut place = base;
        for segment in rest {
            let inside = place
                .home
                .clone()
                .map(|home| Position::Module(home, place.path.clone()))
                .filter(|position| self.scope_at(position).is_some());
            place = match inside {
                Some(position) => match self.in_scope(&position, segment, depth + 1) {
                    Lookup::Found(found) => found,
                    Lookup::Absent => place.child(segment),
                    Lookup::Unknown => return Lookup::Unknown,
                },
                None => place.child(segment),
            };
        }
        Lookup::Found(place)
    }

    /// A name no scope holds: a built-in crate, a dependency of the package, the package's own library, or a name
    /// of the implicit prelude.
    fn outside(&self, here: &Position<'f>, name: &str) -> Lookup {
        let package = self.package_at(here);
        let declared = package.as_ref().is_some_and(|found| {
            found.dependencies.contains_key(name) || (found.library && found.crate_name() == name)
        });
        if declared || BUILT_IN_CRATES.contains(&name) {
            return Lookup::Found(self.external(here, name));
        }
        scope::prelude(name, self.edition_at(here)).map_or(Lookup::Absent, |path| Lookup::Found(Place::outside(path)))
    }

    /// The crate a name stands for: a path dependency's library (read as part of the workspace), the package a
    /// renamed dependency names, the package's own library, or the name as written.
    fn external(&self, here: &Position<'f>, name: &str) -> Place {
        let named = Place {
            home: None,
            path: vec![name.to_string()],
        };
        let Some(package) = self.package_at(here) else {
            return named;
        };
        if let Some(dependency) = package.dependencies.get(name) {
            let local = dependency
                .path
                .as_deref()
                .and_then(manifest::at)
                .filter(|found| found.library);
            return match local {
                Some(found) => Place {
                    home: Some(Home {
                        package: found,
                        root: 0,
                    }),
                    path: Vec::new(),
                },
                None => Place {
                    home: None,
                    path: vec![dependency.package.replace('-', "_")],
                },
            };
        }
        if package.library && package.crate_name() == name {
            return Place {
                home: Some(Home { package, root: 0 }),
                path: Vec::new(),
            };
        }
        named
    }
}

/// What `imported` holds while a glob's own path is resolved.
const GLOB_IMPORT: &str = "*";

/// The scope holder at or around a node: a block, an inline module's body, or the file.
fn holder(node: Node) -> Option<Node> {
    let mut at = Some(node);
    while let Some(inner) = at {
        if inner.kind() == "block" || module_holder(inner) {
            return Some(inner);
        }
        at = parent(inner);
    }
    None
}

fn cache_key(node: Node) -> (usize, usize, u16) {
    (node.start_byte(), node.end_byte(), node.kind_id())
}

fn module_holder(node: Node) -> bool {
    node.kind() == "source_file"
        || (node.kind() == "declaration_list" && parent(node).is_some_and(|outer| outer.kind() == "mod_item"))
}

/// The segments of a written path, generic arguments and spaces dropped and a leading `::` kept as `EXTERN`;
/// `None` for what is not a plain path (`<T as Trait>::f`, `a.b`, `Fn(u8) -> u8`).
pub fn segments(text: &str) -> Option<Vec<String>> {
    if text.trim_start().starts_with('<') {
        return None;
    }
    let mut flat = String::new();
    let mut depth = 0usize;
    for letter in text.chars() {
        match letter {
            '<' => depth += 1,
            '>' => depth = depth.checked_sub(1)?,
            _ if depth > 0 || letter.is_whitespace() => {}
            _ => flat.push(letter),
        }
    }
    let global = flat.starts_with("::");
    let parts: Vec<String> = flat
        .split("::")
        .filter(|part| !part.is_empty())
        .map(scope::plain)
        .collect();
    let plain = |part: &String| {
        part.chars()
            .all(|letter| letter.is_alphanumeric() || matches!(letter, '_' | '$'))
    };
    if depth != 0 || parts.is_empty() || !parts.iter().all(plain) {
        return None;
    }
    Some(if global {
        std::iter::once(EXTERN.to_string()).chain(parts).collect()
    } else {
        parts
    })
}
