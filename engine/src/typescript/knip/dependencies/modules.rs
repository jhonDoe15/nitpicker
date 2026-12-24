//! What each import of a project file stands for in knip's dependency checks: `addImport` of
//! `get-imports-and-exports.ts` and `analyzeSourceFile` of `graph/build.ts`, on knip's own resolver settings
//! (`resolve-module-names.ts`). A name this resolver and the walk over the import graph read differently hands the
//! workspace back.
use super::issues::{Place, known};
use super::manifest::Manifest;
use crate::typescript::knip::files::{Globber, paths};
use crate::typescript::knip::follow::handle::{self, package_name};
use crate::typescript::knip::unused_exports::imports::Named;
use crate::typescript::knip::unused_files::{Analysed, Hand, accepted, hand, is_declaration};
use crate::typescript::resolve::{Modules, is_builtin};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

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

enum Found {
    File(String),
    Package(String),
    Nothing,
}

pub(super) struct Resolver<'a> {
    globber: &'a Globber,
    manifest: &'a Manifest,
    reached: &'a HashSet<PathBuf>,
    maps_paths: bool,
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

impl<'a> Resolver<'a> {
    pub(super) fn new(analysed: &'a Analysed, manifest: &'a Manifest) -> Result<Resolver<'a>, Hand> {
        let tsconfig = std::fs::read_to_string(Path::new(&analysed.cwd).join("tsconfig.json")).unwrap_or_default();
        if tsconfig.contains("rootDirs") {
            return hand("a tsconfig with rootDirs");
        }
        Ok(Resolver {
            globber: &analysed.globber,
            manifest,
            reached: &analysed.reached,
            maps_paths: tsconfig.contains("\"paths\""),
        })
    }

    pub(super) fn imports(&self, file: &Path, named: &[Named]) -> Result<Imports, Hand> {
        let containing = file.to_string_lossy();
        let (mut packages, mut missing, mut local) = (Vec::new(), Vec::new(), Vec::new());
        let mut unresolved = Vec::new();
        for import in named {
            let raw = import.specifier.as_str();
            let place = Place { pos: import.pos, line: import.line, col: import.col };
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
            match self.resolved(raw, file)? {
                Found::Package(package) => {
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
                Found::Nothing if raw.starts_with("virtual:") || raw.starts_with("http") => {}
                Found::Nothing => match external(specifier, false) {
                    Some(package) => missing.push(package),
                    None if self.is_unresolved(specifier, &containing)? => {
                        unresolved.push(Missing { specifier: raw.to_string(), place });
                    }
                    None => {}
                },
            }
        }
        packages.append(&mut missing);
        packages.append(&mut local);
        Ok(Imports { packages, unresolved })
    }

    /// `resolveModuleNameUncached`, checked against the file the import graph follows.
    fn resolved(&self, raw: &str, file: &Path) -> Result<Found, Hand> {
        if raw.contains("node_modules") {
            return hand(format!("an import through node_modules in {}", file.display()));
        }
        let found = self.found(raw, file)?;
        if let Found::File(path) = &found
            && accepted(path)
            && !self.reached.contains(Path::new(path))
        {
            return hand(format!("import {raw} names a file the walk did not reach in {}", file.display()));
        }
        let followed = Modules::shared().followed(raw, file);
        let agrees = match &found {
            Found::File(path) if accepted(path) && !is_declaration(path) => followed == Some(PathBuf::from(path)),
            Found::File(path) => {
                !is_declaration(path) && followed.is_none_or(|other| !accepted(&other.to_string_lossy()))
            }
            Found::Package(_) | Found::Nothing => followed.is_none(),
        };
        if matches!(&found, Found::Package(name) if name == ".store") {
            return hand("a package in a Yarn store");
        }
        if agrees { Ok(found) } else { hand(format!("import {raw} resolves differently in {}", file.display())) }
    }

    fn found(&self, raw: &str, file: &Path) -> Result<Found, Hand> {
        let specifier = sanitized(raw);
        if is_builtin(specifier) {
            return Ok(Found::Nothing);
        }
        let containing = file.to_string_lossy();
        if let Some(path) = handle::resolve(specifier, &containing) {
            return Ok(match path.contains("node_modules") {
                true => Found::Package(attributed(specifier, file, &path)),
                false => Found::File(path),
            });
        }
        if self.maps_paths && Modules::shared().is_mapped(specifier, file) {
            return hand(format!("import {raw} with tsconfig paths in {}", file.display()));
        }
        let own = package_name(specifier).is_some_and(|name| self.manifest.name() == Some(name));
        let maps = |field: &str| self.manifest.json.get(field).is_some();
        if (own && maps("exports")) || (specifier.starts_with('#') && maps("imports")) {
            return hand(format!("import {raw} through the package's own map in {}", file.display()));
        }
        let candidate = beside(specifier, &containing);
        Ok(if Path::new(&candidate).exists() { Found::File(candidate) } else { Found::Nothing })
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

fn beside(specifier: &str, containing: &str) -> String {
    match specifier.starts_with('/') {
        true => specifier.to_string(),
        false => paths::join(&paths::dirname(containing), specifier),
    }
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
fn attributed(specifier: &str, containing: &Path, resolved: &str) -> String {
    let installed = installed_package(resolved);
    let Some(name) = package_name(specifier).filter(|name| *name != installed) else { return installed };
    for dir in containing.ancestors().skip(1) {
        let Ok(root) = std::fs::canonicalize(dir.join("node_modules").join(name)) else { continue };
        return if Path::new(resolved).starts_with(&root) { name.to_string() } else { installed };
    }
    installed
}

/// `getPackageNameFromFilePath` for a file below `node_modules/`.
fn installed_package(path: &str) -> String {
    let Some((_, rest)) = path.rsplit_once("node_modules/") else { return path.to_string() };
    let count = if rest.starts_with('@') { 2 } else { 1 };
    rest.split('/').take(count).collect::<Vec<_>>().join("/")
}

/// `sanitizeSpecifier` of `util/modules.ts`: without a leading `!` or `-`, a loader suffix, a query, a fragment and
/// what follows a protocol-like colon.
fn sanitized(specifier: &str) -> &str {
    if specifier.starts_with("node:") || specifier.starts_with(['/', ':']) || specifier.starts_with("virtual:") {
        return specifier;
    }
    let subpath = specifier.starts_with('#');
    let start = specifier.len() - specifier.trim_start_matches(['!', '-']).len();
    let rest = &specifier[start..];
    let end = rest
        .char_indices()
        .find(|&(at, character)| matches!(character, '!' | '?') || (character == '#' && at > 0))
        .map_or(rest.len(), |(at, _)| at);
    let name = &rest[..end];
    let colon = name.find(':').filter(|&colon| !subpath && !name[..colon].contains('/'));
    &name[..colon.unwrap_or(name.len())]
}
