//! Relative module names (`./x`, `../x`) resolved the way enhanced-resolve does under the dependency-cruiser
//! configuration nitpicker owns: symlinks are not followed, so a request is a plain path join, tried as the raw file,
//! as the file plus each extension, then as a directory with an `index` file. Anything else is left to the caller.
use std::path::{Component, Path, PathBuf};

/// Folds `.` and `..` lexically; the file system is never consulted, because symlinks are not followed.
fn normalized(path: &Path) -> PathBuf {
    let mut folded = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                folded.pop();
            }
            other => folded.push(other.as_os_str()),
        }
    }
    folded
}

fn plain(specifier: &str) -> bool {
    (specifier.starts_with("./") || specifier.starts_with("../"))
        && !specifier.ends_with('/')
        && !specifier.contains(['?', '#', '!', '\\', '\0'])
}

fn with_extension(path: &Path, extension: &str) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(extension);
    PathBuf::from(name)
}

/// The absolute file `specifier` names from `dir`, or `None` when the caller has to resolve it: not a plain relative
/// request, nothing found, or a directory with a `package.json` (its `main` field is not read here).
pub(super) fn resolve(dir: &Path, specifier: &str, extensions: &[String]) -> Option<String> {
    if !plain(specifier) {
        return None;
    }
    let target = normalized(&dir.join(specifier));
    let found = if target.is_file() {
        Some(target)
    } else if let Some(file) = extensions.iter().map(|extension| with_extension(&target, extension)).find(|file| file.is_file()) {
        Some(file)
    } else if target.is_dir() && !target.join("package.json").exists() {
        let index = target.join("index");
        extensions.iter().map(|extension| with_extension(&index, extension)).find(|file| file.is_file())
    } else {
        None
    };
    found.and_then(|file| file.to_str().map(str::to_string))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn fixture(name: &str, files: &[&str]) -> PathBuf {
        let root = std::env::temp_dir().join(format!("nitpicker-relative-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for file in files {
            let path = root.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "").unwrap();
        }
        root
    }

    fn exts() -> Vec<String> {
        [".ts", ".tsx", ".js"].iter().map(|e| e.to_string()).collect()
    }

    fn answer(root: &Path, dir: &str, specifier: &str) -> Option<String> {
        resolve(&root.join(dir), specifier, &exts()).map(|found| found.strip_prefix(root.to_str().unwrap()).unwrap().to_string())
    }

    #[test]
    fn resolves_in_enhanced_resolve_order() {
        let root = fixture(
            "order",
            &["src/b.js", "src/b.tsx", "src/h", "src/h.ts", "src/i.ts", "src/i/index.ts", "src/c/index.tsx", "src/d/package.json", "src/d/index.ts", "up/g.ts"],
        );
        assert_eq!(answer(&root, "src", "./b").as_deref(), Some("/src/b.tsx"), "extension list order");
        assert_eq!(answer(&root, "src", "./h").as_deref(), Some("/src/h"), "raw file before extension");
        assert_eq!(answer(&root, "src", "./i").as_deref(), Some("/src/i.ts"), "file before directory index");
        assert_eq!(answer(&root, "src", "./c").as_deref(), Some("/src/c/index.tsx"));
        assert_eq!(answer(&root, "src", "./d"), None, "directory with package.json is left to the caller");
        assert_eq!(answer(&root, "src/sub", "../../up/g").as_deref(), Some("/up/g.ts"));
        assert_eq!(answer(&root, "src", "./missing"), None);
        assert_eq!(answer(&root, "src", "./b/"), None);
        assert_eq!(answer(&root, "src", "b"), None);
        assert_eq!(answer(&root, "src", "./b?raw"), None);
        let _ = fs::remove_dir_all(&root);
    }
}
