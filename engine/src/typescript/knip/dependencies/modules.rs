//! What each import of a project file stands for in knip's dependency checks: `addImport` of
//! `get-imports-and-exports.ts` and `analyzeSourceFile` of `graph/build.ts`.
use super::issues::{Place, known};
use super::manifest::Manifest;
use crate::typescript::knip::configs::package_from_path;
use crate::typescript::knip::files::{Globber, paths};
use crate::typescript::knip::follow::handle::package_name;
use crate::typescript::knip::resolve::{Found, Resolver, sanitized};
use crate::typescript::knip::scripts::extract_binary;
use crate::typescript::knip::unused_exports::imports::Named;
use crate::typescript::knip::unused_files::{Analysed, Hand};
use std::path::Path;

/// An import of a package: `imports.external` of the file.
pub(super) struct PackageImport {
    pub package: String,
    pub specifier: String,
    pub type_only: bool,
    pub resolved: bool,
    pub place: Place,
}

pub(super) struct Missing {
    pub specifier: String,
    pub place: Place,
}

/// A file's imports in the order `analyze` reports them: packages that resolve, then those that do not, then listed
/// packages that resolve to a project file.
pub(super) struct Imports {
    pub packages: Vec<PackageImport>,
    pub unresolved: Vec<Missing>,
}

pub(super) struct ImportReader<'a> {
    globber: &'a Globber,
    manifest: &'a Manifest,
    resolver: &'a Resolver,
}

/// `extensionAlias` of `util/resolve.ts`, without the extension itself.
const ALIASES: [(&str, &[&str]); 4] = [
    (".js", &[".ts", ".tsx", ".d.ts"]),
    (".jsx", &[".tsx"]),
    (".mjs", &[".mts", ".d.mts"]),
    (".cjs", &[".cts", ".d.cts"]),
];

/// `FOREIGN_FILE_EXTENSIONS` of `constants.ts` and `.json`, which are never reported as unresolved.
const FOREIGN: &str = ".avif .css .eot .gif .html .ico .jpeg .jpg .less .mp3 .png .sass .scss .sh .styl .stylus .svg \
.ttf .webp .woff .woff2 .yaml .yml .json";

impl<'a> ImportReader<'a> {
    pub(super) fn new(analysed: &'a Analysed, manifest: &'a Manifest) -> ImportReader<'a> {
        ImportReader {
            globber: &analysed.globber,
            manifest,
            resolver: &analysed.resolver,
        }
    }

    pub(super) fn imports(&self, file: &Path, named: &[Named]) -> Result<Imports, Hand> {
        let containing = file.to_string_lossy();
        let (mut packages, mut missing, mut local) = (Vec::new(), Vec::new(), Vec::new());
        let mut unresolved = Vec::new();
        for import in named {
            let raw = import.specifier.as_str();
            let place = Place {
                pos: import.pos,
                line: import.line,
                col: import.col,
            };
            let external = |specifier: &str, resolved: bool| {
                package_name(specifier).map(|package| PackageImport {
                    package: package.to_string(),
                    specifier: specifier.to_string(),
                    type_only: import.type_only,
                    resolved,
                    place,
                })
            };
            let specifier = sanitized(raw);
            match self.resolver.resolve(raw, file) {
                Found::Package(path) => {
                    let path = path.to_string_lossy();
                    let through = through_modules(raw);
                    let specifier = through.as_deref().unwrap_or(specifier);
                    let package = known(attributed(specifier, file, &path), "a package in a Yarn store")?;
                    let named_so = package_name(&package).is_none() || package_name(specifier) == Some(&package);
                    packages.extend(external(if named_so { specifier } else { &package }, true));
                }
                Found::File(_) => local.extend(
                    package_name(raw)
                        .filter(|name| {
                            self.manifest.has("dependencies", name) || self.manifest.has("devDependencies", name)
                        })
                        .and_then(|name| external(name, true)),
                ),
                Found::Builtin | Found::Unsure => {}
                Found::Nothing if raw.starts_with("virtual:") || raw.starts_with("http") => {}
                Found::Nothing => match external(specifier, false) {
                    Some(package) => missing.push(package),
                    None if self.is_unresolved(specifier, &containing)? => {
                        unresolved.push(Missing {
                            specifier: raw.to_string(),
                            place,
                        });
                    }
                    None => {}
                },
            }
        }
        packages.append(&mut missing);
        packages.append(&mut local);
        Ok(Imports { packages, unresolved })
    }

    /// The end of the `unresolved` loop of `analyzeSourceFile`: a file that is gitignored, under its own extension or
    /// one it stands for, or that no script engine loads, is not reported.
    fn is_unresolved(&self, specifier: &str, containing: &str) -> Result<bool, Hand> {
        let candidate = paths::join(&paths::dirname(containing), specifier);
        let is_ignored = |path: &str| known(self.globber.is_ignored(path), "gitignore");
        if is_ignored(&candidate)? {
            return Ok(false);
        }
        let extension = extension_of(specifier);
        if let Some((_, others)) = ALIASES.iter().find(|(from, _)| *from == extension) {
            let base = candidate.strip_suffix(extension).unwrap_or(&candidate);
            for other in *others {
                if is_ignored(&format!("{base}{other}"))? {
                    return Ok(false);
                }
            }
        }
        Ok(extension.is_empty() || !FOREIGN.split(' ').any(|foreign| foreign == extension))
    }
}

/// The package that a specifier through `node_modules` names (`getPackageNameFromFilePath`), or the command of a file
/// in its `.bin`.
fn through_modules(raw: &str) -> Option<String> {
    if !raw.contains("node_modules") {
        return None;
    }
    if raw.contains("node_modules/.bin/") {
        return Some(extract_binary(raw));
    }
    package_from_path(raw)
}

/// `path.posix.extname`.
fn extension_of(path: &str) -> &str {
    let name = path.trim_end_matches('/').rsplit('/').next().unwrap_or_default();
    match name.rfind('.') {
        Some(at) if at > 0 && name != ".." => &name[at..],
        _ => "",
    }
}

/// `getAttributedPackageName`: the package a file in `node_modules` belongs to, or the name it is installed under
/// where the import looks first, for a package installed as an alias.
fn attributed(specifier: &str, containing: &Path, resolved: &str) -> Option<String> {
    let installed = package_from_path(resolved)?;
    let Some(name) = package_name(specifier).filter(|name| *name != installed) else {
        return Some(installed);
    };
    for dir in containing.ancestors().skip(1) {
        let Ok(root) = std::fs::canonicalize(dir.join("node_modules").join(name)) else {
            continue;
        };
        return Some(if Path::new(resolved).starts_with(&root) {
            name.to_string()
        } else {
            installed
        });
    }
    Some(installed)
}
