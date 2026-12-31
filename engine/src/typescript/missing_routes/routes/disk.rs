use serde_json::Value;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use walkdir::{DirEntry, WalkDir};

const SCRIPTS: [&str; 3] = ["next dev", "next build", "next start"];

pub struct Package {
    pub folder: String,
    manifest: Value,
}

pub struct Disk {
    pub root: PathBuf,
    pub project: String,
    pub files: Vec<String>,
    pub packages: Vec<Package>,
}

fn is_entered(entry: &DirEntry) -> bool {
    let name = entry.file_name().to_string_lossy();
    let is_hidden = name.starts_with('.') && name != ".well-known" && entry.depth() > 0;
    !(entry.file_type().is_dir() && (is_hidden || name == "node_modules"))
}

impl Package {
    pub fn depends(&self, name: &str, sections: &[&str]) -> bool {
        lists(&self.manifest, name, sections)
    }

    fn runs_next(&self) -> bool {
        let scripts = self.manifest.get("scripts").map(Value::to_string).unwrap_or_default();
        SCRIPTS.iter().any(|command| scripts.contains(command))
    }
}

fn repository_of(project: &Path) -> &Path {
    let is_repository = |folder: &&Path| folder.join(".git").exists();
    project.ancestors().find(is_repository).unwrap_or(project)
}

pub fn may_be_in_app(project: &Path, names: &[String]) -> bool {
    let root = repository_of(project);
    let files: BTreeSet<PathBuf> = names.iter().map(|name| project.join(name)).collect();
    let mut seen = BTreeSet::new();
    files.iter().any(|file| {
        let above = file.ancestors().skip(1).take_while(|folder| folder.starts_with(root));
        let new: Vec<&Path> = above.take_while(|folder| !seen.contains(*folder)).collect();
        seen.extend(new.iter().copied());
        new.iter().any(|folder| holds_next_manifest(folder))
    })
}

fn holds_next_manifest(folder: &Path) -> bool {
    let manifest = Some(folder.join("package.json")).filter(|file| file.is_file());
    let text = manifest.and_then(|file| std::fs::read_to_string(file).ok());
    let manifest = text.and_then(|text| serde_json::from_str(&text).ok());
    manifest.is_some_and(|manifest| needs_next(&manifest))
}

fn needs_next(manifest: &Value) -> bool {
    lists(manifest, "next", &["dependencies", "devDependencies"])
}

fn lists(manifest: &Value, name: &str, sections: &[&str]) -> bool {
    sections
        .iter()
        .any(|section| manifest.get(section).and_then(|entries| entries.get(name)).is_some())
}

impl Disk {
    pub fn of(project: &Path) -> Disk {
        let root = repository_of(project);
        let inside = project
            .strip_prefix(root)
            .map(|under| under.to_string_lossy().replace('\\', "/"));
        let inside = inside
            .ok()
            .filter(|under| !under.is_empty())
            .map_or_else(String::new, |under| under + "/");
        let entries = WalkDir::new(root)
            .sort_by_file_name()
            .into_iter()
            .filter_entry(is_entered);
        let files: Vec<String> = entries
            .filter_map(Result::ok)
            .filter(|entry| entry.file_type().is_file() || entry.path_is_symlink() && entry.path().is_file())
            .filter_map(|entry| {
                Some(
                    entry
                        .path()
                        .strip_prefix(root)
                        .ok()?
                        .to_string_lossy()
                        .replace('\\', "/"),
                )
            })
            .collect();
        let packages = files
            .iter()
            .filter(|file| *file == "package.json" || file.ends_with("/package.json"))
            .filter_map(|file| {
                let manifest: Value = serde_json::from_str(&std::fs::read_to_string(root.join(file)).ok()?).ok()?;
                let names = [
                    "name",
                    "dependencies",
                    "devDependencies",
                    "peerDependencies",
                    "scripts",
                    "workspaces",
                ];
                let folder = file.strip_suffix("package.json")?.to_string();
                names
                    .iter()
                    .any(|name| manifest.get(name).is_some())
                    .then_some(Package { folder, manifest })
            })
            .collect();
        Disk {
            root: root.to_path_buf(),
            project: inside,
            files,
            packages,
        }
    }

    pub fn package_of(&self, file: &str) -> Option<&Package> {
        let holds = self.packages.iter().filter(|package| file.starts_with(&package.folder));
        holds.max_by_key(|package| package.folder.len())
    }

    pub fn has_under(&self, folder: &str) -> bool {
        self.files.iter().any(|file| file.starts_with(folder))
    }

    pub fn config_of(&self, folder: &str, stem: &str) -> Option<String> {
        let endings = ["js", "mjs", "cjs", "ts", "mts", "cts", "jsx", "tsx"];
        let named = endings.iter().map(|ending| format!("{folder}{stem}.{ending}"));
        named.into_iter().find(|name| self.has(name))
    }

    pub fn has(&self, name: &str) -> bool {
        self.files.iter().any(|file| file == name)
    }

    pub fn is_app(&self, package: &Package) -> bool {
        let folder = &package.folder;
        let has_folder = || {
            ["app/", "pages/", "src/app/", "src/pages/"]
                .iter()
                .any(|name| self.has_under(&format!("{folder}{name}")))
        };
        needs_next(&package.manifest)
            && (package.runs_next() || self.config_of(folder, "next.config").is_some() || has_folder())
    }
}
