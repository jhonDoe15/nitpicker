//! What one file depends on, told the way dependency-cruiser tells it.
use super::manifests::Manifests;
use super::names::Name;
use super::resolution::Names;
use super::types::{Context, Kind, located};
use super::{Resolution, folder_of};
use crate::engine::collation::locale_compare;
use crate::engine::guard;
use crate::typescript::import_graph::request::Cruise;
use crate::typescript::imports::{self, FileImports};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// The extensions the engine reads as dependency-cruiser does. A declaration file, a `.jsx` one and the languages with a
/// compiler of their own are read there.
const READ: [&str; 7] = [".ts", ".tsx", ".mts", ".cts", ".js", ".mjs", ".cjs"];
const TYPE_ONLY: &str = "type-only";

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Dependency {
    pub module: String,
    pub module_system: Kind,
    pub dynamic: bool,
    #[serde(default)]
    pub exotically_required: bool,
    #[serde(default)]
    pub dependency_types: Vec<Kind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pre_compilation_only: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub protocol: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mime_type: Option<String>,
    #[serde(default)]
    pub resolved: String,
    #[serde(default)]
    pub core_module: bool,
    #[serde(default)]
    pub could_not_resolve: bool,
    #[serde(default)]
    pub followable: bool,
    #[serde(default)]
    pub matches_do_not_follow: bool,
}

/// Where a name leads, and whether its kinds are known already, because dependency-cruiser told them.
pub type Resolved = Option<(Resolution, bool)>;
pub type Extracted = Vec<(Dependency, Resolved)>;

impl Dependency {
    /// A dependency as the statement of this kind names it, before the name is looked up.
    fn named(text: &str, kind: &str) -> Dependency {
        let (module_system, kinds): (&'static str, &'static [&'static str]) = match kind {
            "import-type-only" => ("es6", &[TYPE_ONLY, "import"]),
            "export" => ("es6", &["export"]),
            "export-type-only" => ("es6", &[TYPE_ONLY, "export"]),
            "import-equals" => ("cjs", &["import-equals"]),
            "tsd-file" => ("tsd", &["triple-slash-directive", "triple-slash-file-reference"]),
            "tsd-type" => ("tsd", &["triple-slash-directive", "triple-slash-type-reference"]),
            "tsd-amd" => ("tsd", &["triple-slash-directive", "triple-slash-amd-dependency"]),
            "require" => ("cjs", &["require"]),
            "dynamic-import" => ("es6", &["dynamic-import"]),
            "type-import" => ("es6", &["type-import"]),
            _ => ("es6", &["import"]),
        };
        let name = Name::of(text);
        Dependency {
            module: name.module,
            module_system: module_system.into(),
            dynamic: kind == "dynamic-import",
            exotically_required: false,
            dependency_types: kinds.iter().map(|kind| Kind::from(*kind)).collect(),
            pre_compilation_only: Some(false),
            protocol: name.protocol,
            mime_type: name.mime_type,
            resolved: String::new(),
            core_module: false,
            could_not_resolve: false,
            followable: false,
            matches_do_not_follow: false,
        }
    }

    pub fn is_followed(&self) -> bool {
        self.followable && !self.matches_do_not_follow
    }

    /// What tells two dependencies of a file apart, and what they are sorted by.
    fn key(&self) -> String {
        let type_only = self.dependency_types.iter().any(|kind| kind == TYPE_ONLY);
        format!("{} {} {type_only}", self.module, self.module_system)
    }

    /// The name that is looked up: without the webpack loaders before it.
    fn looked_up(&self) -> &str {
        self.module.rsplit('!').next().unwrap_or_default()
    }
}

/// The dependencies of a file in the order of its statements, once per name and kind. One that is gone from the
/// JavaScript the file compiles to is there before compilation only.
fn listed(imports: &FileImports) -> Vec<Dependency> {
    let kept: HashSet<(&str, bool)> = imports
        .kept
        .iter()
        .map(|(module, dynamic)| (module.as_str(), *dynamic))
        .collect();
    let mut seen = HashSet::new();
    let mut dependencies = Vec::new();
    for (text, kind) in &imports.dependencies {
        let mut dependency = Dependency::named(text, kind);
        if !kept.contains(&(text.as_str(), dependency.dynamic)) {
            dependency.pre_compilation_only = Some(true);
            dependency.dependency_types.push("pre-compilation-only".into());
        }
        if seen.insert(dependency.key()) {
            dependencies.push(dependency);
        }
    }
    dependencies
}

/// The files of a cruise, read once each.
pub struct Files<'c> {
    cruise: &'c Cruise,
    names: Names<'c>,
    manifests: Manifests,
    transpile: Option<imports::Transpile>,
}

impl<'c> Files<'c> {
    pub fn new(cruise: &'c Cruise) -> Files<'c> {
        Files {
            cruise,
            names: Names::new(cruise),
            manifests: Manifests::new(cruise.base(), cruise.options.combined_dependencies),
            transpile: cruise.request.transpile.clone(),
        }
    }

    /// Reads one file and looks its names up, except those only dependency-cruiser can look up. An error says why
    /// dependency-cruiser has to read the file.
    pub fn extract(&self, file: &str) -> Result<Extracted, String> {
        let transpile = self
            .transpile
            .as_ref()
            .ok_or("compiler options the engine does not follow")?;
        let ending = imports::gather::walk::extension(file);
        if !READ.contains(&ending) {
            return Err(format!("a {ending} file"));
        }
        let path = self.cruise.base().join(file);
        let path = path.to_str().ok_or("a path that is not text")?;
        let imports = guard::file("typescript-import-graph", file, || imports::of_file(path, transpile))
            .and_then(|imports| imports)?;
        let folder = folder_of(self.cruise.base(), file);
        Ok(listed(&imports)
            .into_iter()
            .map(|dependency| {
                let found = self.names.resolve(&folder, dependency.looked_up());
                (dependency, found.map(|found| (found, false)))
            })
            .collect())
    }

    fn is_unfollowed(&self, dependency: &Dependency) -> Result<bool, String> {
        let options = &self.cruise.options;
        let by_path = match &options.do_not_follow {
            Some(path) => path.test(&dependency.resolved)?,
            None => false,
        };
        let mut kinds = dependency.dependency_types.iter();
        Ok(by_path || kinds.any(|kind| options.unfollowed_types.iter().any(|unfollowed| kind == unfollowed)))
    }

    fn is_kept(&self, dependency: &Dependency) -> Result<bool, String> {
        let options = &self.cruise.options;
        let included = match &options.include_only {
            Some(path) => path.test(&dependency.resolved)?,
            None => true,
        };
        Ok(included && !options.exclude.matches(&dependency.resolved)?)
    }

    /// The dependencies with everything told about where they lead, sorted, without those the options leave out.
    pub fn finished(&self, file: &str, extracted: Extracted) -> Result<Vec<Dependency>, String> {
        let manifest = self.manifests.of(&folder_of(self.cruise.base(), file))?;
        let context = Context {
            patterns: &self.cruise.patterns,
            aliases: &self.cruise.request.aliases,
            manifest: manifest.as_deref(),
        };
        let mut kept = Vec::new();
        for (mut dependency, found) in extracted {
            let (found, is_typed) = found.ok_or("a name nothing is known of")?;
            if !is_typed {
                let mut kinds: Vec<Kind> = located(&found, dependency.looked_up(), &context)?
                    .into_iter()
                    .map(Kind::from)
                    .collect();
                if !found.could_not_resolve {
                    kinds.append(&mut dependency.dependency_types);
                }
                dependency.dependency_types = kinds;
            }
            dependency.resolved = found.resolved;
            dependency.core_module = found.core_module;
            dependency.could_not_resolve = found.could_not_resolve;
            dependency.matches_do_not_follow = self.is_unfollowed(&dependency)?;
            dependency.followable = found.followable && !dependency.matches_do_not_follow;
            if self.is_kept(&dependency)? {
                kept.push((dependency.key(), dependency));
            }
        }
        kept.sort_by(|(left, _), (right, _)| locale_compare(left, right));
        Ok(kept.into_iter().map(|(_, dependency)| dependency).collect())
    }
}
