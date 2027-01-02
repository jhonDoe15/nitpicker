//! Builds the type index for one run: JDK and class path first, then every source class in passes.
mod build;
mod class_objects;
mod declared;
mod fields;
mod jdk;
mod source;

use super::index::TypeIndex;
use crate::engine::runner::kept::KeptFiles;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

pub use build::build;
pub use class_objects::outline;
pub use fields::integer_value;
pub use jdk::jdk_major;

pub type ChangingMethods = std::sync::Mutex<std::collections::HashMap<(String, String, usize, bool), bool>>;

/// What the run's files store into fields, by declaring class (`?` for one the store does not tell) and name: the
/// files that do, and the fields stored into outside constructors and initializers.
#[derive(Default)]
pub struct FieldStores {
    pub writers: HashMap<(String, String), HashSet<String>>,
    pub rewritten: HashSet<(String, String)>,
}

#[derive(Default)]
pub struct JavaProject {
    pub index: TypeIndex,
    /// The source file that declares each class of the run.
    pub sources: std::collections::HashMap<String, String>,
    /// Classes whose `Class` object the code names: a class literal, or an `assert`, which reads the top class's.
    pub literals: HashSet<String>,
    /// Classes whose member names are the form they are written in elsewhere (see `serialized`).
    pub serialized: std::sync::OnceLock<HashSet<String>>,
    /// The encoding the run reads its sources in, `None` for the default.
    pub encoding: Option<crate::engine::encoding::Charset>,
    /// The project's `volatile` fields, as the class that declares them and their name.
    pub volatiles: HashSet<(String, String)>,
    /// The project's final fields initialized to `null`.
    pub null_finals: HashSet<(String, String)>,
    /// Integer constants the project declares, by field name; `None` when two declarations disagree.
    pub numbers: HashMap<String, Option<i64>>,
    pub changing: ChangingMethods,
    /// Filled before the first file is checked when a selected SpotBugs pattern may ask, else when first asked.
    pub stores: std::sync::OnceLock<FieldStores>,
    /// The one string value every store of each field gives, as SpotBugs sums them up, read when first asked.
    pub string_fields: std::sync::OnceLock<HashMap<(String, String), Option<String>>>,
    /// The classes some class of the sources extends.
    pub extended: HashSet<String>,
    /// With Lombok: the class files of the source classes, by binary name (see `compiled`).
    pub compiled: HashMap<String, super::compiled::CompiledClass>,
    /// With Lombok: the index name of each source class that has a class file, by binary name.
    pub binaries: HashMap<String, String>,
    /// `--audit-calls`: the class directories `_CallAudit` reads.
    pub audit_classes: Vec<PathBuf>,
    /// The class folders on the class path: those of other languages and of other modules.
    pub class_folders: Vec<PathBuf>,
    /// The settings of the request the project was built for, and a number no other project of the process has.
    pub request: crate::engine::request::Request,
    pub run: u64,
    /// How the code uses the fields some Error Prone fixes change (see `field_uses`).
    pub field_uses: HashMap<(String, String), u8>,
    /// The files of the run the visit of a module request keeps parsed.
    pub kept: std::sync::Arc<KeptFiles>,
}

pub(crate) fn jdk_modules() -> Vec<PathBuf> {
    let home = jdk::jdk_home();
    let mut modules: Vec<PathBuf> = std::fs::read_dir(home.join("jmods"))
        .map_or_default(|entries| entries.filter_map(Result::ok).map(|entry| entry.path()).collect());
    modules.sort();
    let image = home.join("lib").join("modules");
    if modules.is_empty() && image.is_file() {
        if super::jimage::classes(&image).is_none() {
            // A run that cannot see the JDK's classes would report wrongly: the caller runs the tools instead.
            let line = format!(
                "nitpicker-engine: cannot read the class files of {} (compressed, or an unknown version)",
                image.display()
            );
            crate::engine::stop::stop(2, &line);
        }
        return vec![image];
    }
    if modules.is_empty() {
        eprintln!("nitpicker-engine: no jmods folder or lib/modules under --jdk or JAVA_HOME; JDK types are unknown");
    }
    modules
}

/// The modules of a module path: a folder without `module-info.class` holds modules, as javac reads it, each a jar
/// or a folder of its own.
pub(crate) fn module_entries(path: &[PathBuf]) -> Vec<PathBuf> {
    path.iter()
        .flat_map(|entry| {
            if !entry.is_dir() || entry.join("module-info.class").exists() {
                return vec![entry.clone()];
            }
            let mut held: Vec<PathBuf> = std::fs::read_dir(entry).map_or_default(|listed| {
                listed
                    .flatten()
                    .map(|child| child.path())
                    .filter(|child| child.is_dir() || child.extension().is_some_and(|extension| extension == "jar"))
                    .collect()
            });
            held.sort();
            held
        })
        .collect()
}
