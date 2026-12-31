use crate::typescript::sibling_files::walk::is_run_file;
use rayon::prelude::*;
use serde_json::Value;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

const SKIPPED: &[&str] = &[
    "node_modules",
    ".git",
    ".next",
    ".turbo",
    ".output",
    ".nuxt",
    ".svelte-kit",
    ".vercel",
    "storybook-static",
    ".yarn",
    ".pnpm-store",
];
const BUILT: &[&str] = &["dist", "coverage", "target"];
const MANIFESTS: &[&str] = &["package.json", "Cargo.toml", "pom.xml"];
const LARGEST: u64 = 4_000_000;

pub struct File {
    pub path: String,
    pub text: String,
}

struct Package {
    folder: String,
    name: String,
    exposes: bool,
}

pub struct Repository {
    root: PathBuf,
    pub files: Vec<File>,
    packages: Vec<Package>,
    libraries: HashSet<String>,
    tools: HashSet<String>,
}

fn root_of(project: &Path) -> PathBuf {
    let project = std::fs::canonicalize(project).unwrap_or_else(|_| project.to_path_buf());
    if let Some(root) = project.ancestors().find(|folder| folder.join(".git").exists()) {
        return root.to_path_buf();
    }
    let packages = project
        .ancestors()
        .filter(|folder| folder.join("package.json").is_file());
    let outermost = packages.last().map(Path::to_path_buf);
    outermost.unwrap_or(project)
}

fn is_skipped(folder: &Path) -> bool {
    let name = folder.file_name().and_then(|name| name.to_str()).unwrap_or_default();
    let in_package = || {
        folder
            .parent()
            .is_some_and(|parent| MANIFESTS.iter().any(|file| parent.join(file).is_file()))
    };
    SKIPPED.contains(&name) || (BUILT.contains(&name) && in_package() && !folder.join("Cargo.toml").is_file())
}

fn listed(root: &Path) -> Vec<PathBuf> {
    let kept =
        |entry: &walkdir::DirEntry| entry.depth() == 0 || !entry.file_type().is_dir() || !is_skipped(entry.path());
    let mut files: Vec<PathBuf> = walkdir::WalkDir::new(root)
        .into_iter()
        .filter_entry(kept)
        .filter_map(Result::ok)
        .filter(|entry| !is_run_file(&entry.file_name().to_string_lossy()))
        .filter(|entry| entry.file_type().is_file() && entry.metadata().is_ok_and(|data| data.len() <= LARGEST))
        .map(walkdir::DirEntry::into_path)
        .collect();
    files.sort();
    files
}

fn package(file: &File, [libraries, tools]: &mut [HashSet<String>; 2]) -> Option<Package> {
    let folder = match file.path.rsplit_once('/') {
        Some((folder, "package.json")) => folder,
        None if file.path == "package.json" => "",
        _ => return None,
    };
    let manifest: Value = serde_json::from_str(&file.text).ok()?;
    for group in [
        "dependencies",
        "devDependencies",
        "optionalDependencies",
        "peerDependencies",
    ] {
        if let Some(named) = manifest[group].as_object() {
            let into = if group == "devDependencies" {
                &mut *tools
            } else {
                &mut *libraries
            };
            into.extend(named.keys().cloned());
        }
    }
    let private = manifest["private"].as_bool() == Some(true);
    let exposes = !private
        && ["exports", "main", "module"]
            .iter()
            .any(|field| !manifest[*field].is_null());
    let name = manifest["name"].as_str().unwrap_or_default().to_string();
    Some(Package {
        folder: folder.to_string(),
        name,
        exposes,
    })
}

/// What `read` makes of each file under a repository's root that `keeps` lets in, in the order of their paths.
pub fn each_file<T: Send>(root: &Path, keeps: fn(&Path) -> bool, read: impl Fn(File) -> T + Sync) -> Vec<T> {
    let kept: Vec<PathBuf> = listed(root).into_iter().filter(|path| keeps(path)).collect();
    let open = |path: &PathBuf| {
        let bytes = std::fs::read(path).ok()?;
        let text =
            String::from_utf8(bytes).unwrap_or_else(|lost| String::from_utf8_lossy(lost.as_bytes()).into_owned());
        Some(read(File {
            path: relative(root, path)?,
            text,
        }))
    };
    kept.par_iter().filter_map(open).collect()
}

/// Whether every git submodule of the repository is checked out.
pub fn is_whole(root: &Path) -> bool {
    let modules = std::fs::read_to_string(root.join(".gitmodules")).unwrap_or_default();
    modules
        .lines()
        .filter_map(|line| line.trim().strip_prefix("path")?.trim_start().strip_prefix('='))
        .all(|path| std::fs::read_dir(root.join(path.trim())).is_ok_and(|mut entries| entries.next().is_some()))
}

impl Repository {
    pub fn open(project: &Path) -> Repository {
        let root = root_of(project);
        let files = each_file(&root, super::mentions::may_read, |file| file);
        let mut named = [HashSet::new(), HashSet::new()];
        let packages: Vec<Package> = files.iter().filter_map(|file| package(file, &mut named)).collect();
        for package in &packages {
            for names in &mut named {
                names.remove(&package.name);
            }
        }
        let [libraries, tools] = named;
        Repository {
            root,
            files,
            packages,
            libraries,
            tools,
        }
    }

    pub fn is_whole(&self) -> bool {
        is_whole(&self.root)
    }

    pub fn relative(&self, path: &Path) -> Option<String> {
        relative(&self.root, &std::fs::canonicalize(path).ok()?)
    }

    fn package_of(&self, file: &str) -> Option<&Package> {
        let holds = |package: &&Package| package.folder.is_empty() || file.starts_with(&format!("{}/", package.folder));
        self.packages
            .iter()
            .filter(holds)
            .max_by_key(|package| package.folder.len())
    }

    pub fn is_library(&self, file: &str) -> bool {
        self.package_of(file).is_some_and(|package| package.exposes)
    }

    pub fn package_name(&self, file: &str) -> &str {
        self.package_of(file).map_or("", |package| package.name.as_str())
    }

    pub fn share_package(&self, left: &str, right: &str) -> bool {
        let folder = |file| self.package_of(file).map(|package| package.folder.as_str());
        folder(left) == folder(right)
    }

    pub fn is_dependency(&self, specifier: &str) -> bool {
        let slash = specifier
            .match_indices('/')
            .nth(usize::from(specifier.starts_with('@')));
        let name = slash.map_or(specifier, |(at, _)| &specifier[..at]);
        name == "process" || specifier.contains(':') || self.libraries.contains(name) || self.tools.contains(name)
    }

    pub fn is_own(&self, specifier: &str) -> bool {
        [".", "@/", "~/", "#/"].iter().any(|start| specifier.starts_with(start))
            || self
                .own_names()
                .any(|own| specifier == own || specifier.starts_with(&format!("{own}/")))
    }

    pub fn own_names(&self) -> impl Iterator<Item = &str> {
        self.packages
            .iter()
            .map(|package| package.name.as_str())
            .filter(|name| !name.is_empty())
    }

    pub fn libraries(&self) -> impl Iterator<Item = &str> {
        self.libraries.iter().map(String::as_str)
    }

    pub fn tools(&self) -> impl Iterator<Item = &str> {
        self.tools.iter().map(String::as_str)
    }
}

fn relative(root: &Path, path: &Path) -> Option<String> {
    Some(path.strip_prefix(root).ok()?.to_str()?.replace('\\', "/"))
}
