//! The modules of one run as a build: which module compiled each in-build dependency of a module (its "home"), and
//! the order that follows from it. A module is analysed after the modules it depends on, and reads what they
//! found out about their own classes instead of working it out again in its own view. So each class is
//! summarised once per build, with the class path it was compiled against: a helper's I/O through a library that
//! only the helper's module sees is known to every module that calls the helper.
//!
//! A dependency entry that is a `main` folder of exactly one other module has that module as its home. In a jar,
//! each class has its own: the one module whose `main` folders hold the same class file under that name, so a jar
//! that packs a module's classes with others (shaded libraries) still reads the module's classes from its
//! analysis. Any other class (a test fixtures folder, the shaded part of a jar) has no home and is analysed in
//! the view of the module that depends on it.
mod order;
pub mod release;
pub mod session;
mod stamps;

use super::class_file;
use super::classes::store::{Entry, Jar, Store};
use super::request::Module;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Where the classes of a dependency entry were compiled: all in one module, or each class of a jar by its
/// resource name.
enum Home {
    Whole(usize),
    Classes(Arc<HashMap<String, usize>>),
}

#[derive(Default)]
pub struct Build {
    /// For each module, the homes of each of its dependency entries that has any.
    homes: Vec<HashMap<String, Home>>,
    /// For each module, the modules it reads from, in the order of its dependency entries.
    needs: Vec<Vec<usize>>,
    /// For each module, the class path entries of the modules behind it that its own class path lacks.
    behind: Vec<Vec<Arc<str>>>,
    used: Vec<bool>,
}

fn real(entry: &str) -> PathBuf {
    std::fs::canonicalize(entry).unwrap_or_else(|_| PathBuf::from(entry))
}

/// The class files of the `main` folders of every module, by resource name: the module, the size of the file and
/// where it is, or `None` for a name that more than one module has.
type Compiled = HashMap<String, Option<(usize, u64, PathBuf)>>;

fn compiled(store: &Store, modules: &[&Module]) -> Compiled {
    let mut found = Compiled::new();
    for (at, module) in modules.iter().enumerate() {
        for folder in unique(module.main.iter().map(|folder| real(folder))) {
            let names = store.files_in(&folder);
            for name in names.iter().filter(|name| class_file(name)) {
                add_compiled(&mut found, at, (&folder, name));
            }
        }
    }
    found
}

/// Keeps a class file that one module alone has, and that can be read.
fn add_compiled(found: &mut Compiled, at: usize, (folder, name): (&Path, &str)) {
    let file = folder.join(name);
    let size = std::fs::metadata(&file).map(|file| file.len()).ok();
    let owner = found
        .entry(name.to_string())
        .or_insert(size.map(|size| (at, size, file)));
    if owner.as_ref().is_some_and(|(known, ..)| *known != at) || size.is_none() {
        *owner = None;
    }
}

/// The home of each class of a jar that is a copy of a class file of a module.
fn jar_homes(jar: &Jar, compiled: &Compiled) -> Option<Home> {
    let home = |name: &String| {
        let (module, size, file) = compiled.get(name)?.as_ref()?;
        let same = jar.size(name) == Some(*size) && jar.read(name)? == std::fs::read(file).ok()?;
        same.then(|| (name.clone(), *module))
    };
    let homes: HashMap<String, usize> = jar
        .names
        .iter()
        .filter(|name| class_file(name))
        .filter_map(home)
        .collect();
    (!homes.is_empty()).then(|| Home::Classes(Arc::new(homes)))
}

/// The homes of the dependency entries of each module of `wanted`, among all `modules`.
fn homes(store: &Store, modules: &[&Module], wanted: &[&Module]) -> Vec<HashMap<String, Home>> {
    let mut owners: HashMap<PathBuf, Option<usize>> = HashMap::new();
    for (at, module) in modules.iter().enumerate() {
        for folder in &module.main {
            let owner = owners.entry(real(folder)).or_insert(Some(at));
            *owner = owner.filter(|known| *known == at);
        }
    }
    let compiled = std::cell::OnceCell::new();
    let mut jars: HashMap<PathBuf, Option<Home>> = HashMap::new();
    let mut home = |entry: &str| match store.entry(entry) {
        Entry::Folder(_) => owners.get(&real(entry)).copied().flatten().map(Home::Whole),
        Entry::Archive(jar) => {
            let packed = || jar_homes(&jar, compiled.get_or_init(|| self::compiled(store, modules)));
            match jars.entry(jar.path.clone()).or_insert_with(packed) {
                Some(Home::Classes(homes)) => Some(Home::Classes(homes.clone())),
                _ => None,
            }
        }
        Entry::Neither => None,
    };
    let of = |module: &&Module| {
        module
            .dependency
            .iter()
            .filter_map(|entry| Some((entry.clone(), home(entry)?)))
            .collect()
    };
    wanted.iter().map(of).collect()
}

/// The entries of a module's own class path, which the modules behind it add to the lookups of others.
fn lookup(module: &Module) -> Vec<Arc<str>> {
    let entries = module.main.iter().chain(&module.classpath).chain(&module.dependency);
    entries.map(|entry| Arc::from(entry.as_str())).collect()
}

fn named(homes: &HashMap<String, Home>, module: &Module, at: usize) -> Vec<usize> {
    let named = module
        .dependency
        .iter()
        .filter_map(|entry| homes.get(entry))
        .flat_map(modules_of);
    unique(named.filter(|home| *home != at))
}

/// The entries of `further` that the class path of `own` lacks.
fn lacking<'a>(own: &[Arc<str>], further: impl Iterator<Item = &'a Arc<str>>) -> Vec<Arc<str>> {
    let own: HashSet<&Arc<str>> = own.iter().collect();
    unique(further.filter(|entry| !own.contains(entry)).cloned())
}

/// The modules a home names, lowest first.
fn modules_of(home: &Home) -> Vec<usize> {
    match home {
        Home::Whole(module) => vec![*module],
        Home::Classes(homes) => {
            let mut modules = unique(homes.values().copied());
            modules.sort_unstable();
            modules
        }
    }
}

fn unique<T: Clone + Eq + std::hash::Hash>(items: impl IntoIterator<Item = T>) -> Vec<T> {
    let mut seen = HashSet::new();
    items.into_iter().filter(|item| seen.insert(item.clone())).collect()
}

impl Build {
    /// Every module on its own, as the Java pass sees it: no homes, any order.
    pub fn apart(modules: usize) -> Build {
        let homes = (0..modules).map(|_| HashMap::new()).collect();
        Build {
            homes,
            needs: vec![Vec::new(); modules],
            behind: vec![Vec::new(); modules],
            used: vec![false; modules],
        }
    }

    pub fn of(store: &Store, modules: &[Module]) -> Build {
        let all: Vec<&Module> = modules.iter().collect();
        let homes = homes(store, &all, &all);
        let of = |(at, module): (usize, &Module)| named(&homes[at], module, at);
        let mut needs: Vec<Vec<usize>> = modules.iter().enumerate().map(of).collect();
        let order = order::acyclic(&mut needs);
        let lookups: Vec<Vec<Arc<str>>> = modules.iter().map(lookup).collect();
        let mut behind: Vec<Vec<Arc<str>>> = vec![Vec::new(); modules.len()];
        let mut used = vec![false; modules.len()];
        for at in order {
            let further = needs[at]
                .iter()
                .flat_map(|home| lookups[*home].iter().chain(&behind[*home]));
            behind[at] = lacking(&lookups[at], further);
            needs[at].iter().for_each(|home| used[*home] = true);
        }
        Build {
            homes,
            needs,
            behind,
            used,
        }
    }

    /// The build as the last of `modules` sees it, when the others are already analysed: `behind` holds what each
    /// of the others has behind it. Other modules may read what the last one finds out.
    pub fn last(store: &Store, modules: &[&Module], behind: &[&[Arc<str>]]) -> Build {
        let at = behind.len();
        let module = modules[at];
        let mut homes_of = homes(store, modules, &[module]);
        let needs = named(&homes_of[0], module, at);
        let further = needs
            .iter()
            .flat_map(|home| lookup(modules[*home]).into_iter().chain(behind[*home].to_vec()));
        let further: Vec<Arc<str>> = further.collect();
        let mut build = Build::apart(modules.len());
        build.behind[at] = lacking(&lookup(module), further.iter());
        build.homes[at] = homes_of.remove(0);
        build.needs[at] = needs;
        build.used[at] = true;
        build
    }

    /// The module whose analysis a module reads for a class of one of its dependency entries; `resource` is the
    /// name of the class file in the entry.
    pub fn home(&self, module: usize, entry: &str, resource: &str) -> Option<usize> {
        let home = match self.homes[module].get(entry)? {
            Home::Whole(home) => *home,
            Home::Classes(homes) => *homes.get(resource)?,
        };
        self.needs[module].contains(&home).then_some(home)
    }

    pub fn behind(&self, module: usize) -> &[Arc<str>] {
        &self.behind[module]
    }

    /// Whether another module reads what this one finds out.
    pub fn used(&self, module: usize) -> bool {
        self.used[module]
    }

    /// Runs the work of every module on the thread pool, each after the modules it needs.
    pub fn each(&self, work: impl Fn(usize) + Sync) {
        order::run(&self.needs, work);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn module(root: &Path, name: &str, dependency: &[&str]) -> Module {
        let folder = |name: &str| root.join(name).to_string_lossy().into_owned();
        std::fs::create_dir_all(root.join(name)).expect("folder");
        let dependency: Vec<String> = dependency.iter().map(|name| folder(name)).collect();
        Module {
            main: vec![folder(name)],
            classpath: dependency.clone(),
            dependency,
            ..Module::default()
        }
    }

    #[test]
    fn a_main_folder_is_the_home_of_the_entries_that_name_it() {
        let root = std::env::temp_dir().join(format!("np-effects-build-{}", std::process::id()));
        let modules = [
            module(&root, "app", &["service", "fixtures"]),
            module(&root, "service", &["store"]),
            module(&root, "store", &[]),
        ];
        std::fs::create_dir_all(root.join("fixtures")).expect("folder");
        let build = Build::of(&Store::default(), &modules);
        let entry = |name: &str| root.join(name).to_string_lossy().into_owned();
        assert_eq!(build.home(0, &entry("service"), "a/B.class"), Some(1));
        assert_eq!(build.home(0, &entry("fixtures"), "a/B.class"), None);
        assert_eq!(build.home(1, &entry("store"), "a/B.class"), Some(2));
        assert_eq!((build.used(0), build.used(1), build.used(2)), (false, true, true));
        let behind: Vec<&str> = build.behind(0).iter().map(|entry| &**entry).collect();
        assert_eq!(behind, vec![entry("store")]);
        assert!(build.behind(1).is_empty());
        let _ = std::fs::remove_dir_all(root);
    }
}
