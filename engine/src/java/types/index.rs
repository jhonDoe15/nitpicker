//! Project-wide type index: classes from the JDK, jars and class folders, and from the parsed sources.
use super::classfile;
use super::model::{ClassInfo, Field, Method, OBJECT, Type, flag};
use super::wildcard_names::{ClassFileNames, WildcardNames};
use rayon::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

#[path = "class_scan.rs"]
mod class_scan;
#[path = "entries.rs"]
pub mod entries;
use entries::{Kind, Stored};
#[path = "class_names.rs"]
mod class_names;
use class_names::{ByName, ClassNames, Known};
#[cfg(test)]
#[path = "class_scan_tests.rs"]
mod class_scan_tests;

/// Where the bytes of a class not read yet are.
enum Origin {
    Archive(Arc<Mutex<Archive>>, usize),
    File(PathBuf),
    /// In a JDK's `lib/modules`: the offset and size of the class file.
    Image(Arc<super::jimage::Image>, u64, u64),
}

type Archive = zip::ZipArchive<std::io::BufReader<std::fs::File>>;

/// A class of the index's own. Classes of jars and class folders are read and parsed when first asked for:
/// a run touches a small part of its class path.
enum Slot {
    Ready(ClassInfo),
    Later(Arc<Stored>),
}

#[derive(Default)]
pub struct TypeIndex {
    classes: ClassNames,
    /// Ancestors per class, kept once the index no longer changes.
    lineages: std::sync::RwLock<FxHashMap<String, std::sync::Arc<Vec<String>>>>,
    /// The same for the SpotBugs view (`lineage_seen`): a hidden ancestor is listed and not expanded.
    lineages_seen: std::sync::RwLock<FxHashMap<String, std::sync::Arc<Vec<String>>>>,
    /// What each constant field came to, by owner, name and how deep it was asked, kept like the ancestors: a
    /// constant that uses the one before twice would otherwise be folded twice as often with every step.
    pub(super) folded_fields: std::sync::RwLock<HashMap<(String, String, usize), Option<super::guards::Value>>>,
    /// The entries SpotBugs can load (`--spotbugs-classpath`), canonical where possible. `None`: every entry is visible.
    view: Option<HashSet<PathBuf>>,
    /// Classes whose winning entry is outside the view. SpotBugs cannot load them; a source class of the same name replaces them.
    hidden: HashSet<String>,
    /// Per class, whether NullAway takes its code as checked.
    checked: std::sync::RwLock<HashMap<String, bool>>,
    /// Per method name and number of parameters: the source classes that declare such an instance method.
    declaring: OnceLock<HashMap<(String, usize), Vec<String>>>,
    value_classes: OnceLock<Vec<String>>,
    /// The one read of the class files for the marks, the guards and the wildcard names; see `class_scan`.
    scan: OnceLock<class_scan::ClassScan>,
    /// The request's narrowing of `_ErrorProne` (`None`: every check): the scan reads wildcard names only for
    /// `UnsafeWildcard`. Set by `project::build`.
    pub errorprone_checks: Option<Vec<String>>,
    /// The archives of the JDK's own classes.
    jdk_archives: HashSet<usize>,
    /// The class files under `META-INF/versions` of the class path's multi-release jars.
    versioned: Vec<Arc<Stored>>,
    /// A class path jar's manifest names more entries with `Class-Path` that exist, which javac reads and the index
    /// does not.
    pub manifest_paths: bool,
    /// Some `? super` argument written in the sources can break a bound, or a unicode escape could spell one; see
    /// `super_wildcards`. Set by `project::build`.
    pub source_super_wildcards: bool,
    /// The names through which the sources' unsafe `? super` arguments reach other files; `None` when one cannot be
    /// placed. See `wildcard_names`. Set by `project::build`.
    pub source_wildcard_names: Option<WildcardNames>,
    settled: bool,
    /// The classes of the class path and of the JDK; a name in both counts twice.
    pub binary_classes: usize,
    pub source_classes: usize,
    /// Packages whose methods must have their result used, each with its subpackages: the outermost source packages.
    pub checked_packages: Vec<String>,
    /// The sources were compiled with Lombok: see `Options::lombok`.
    pub lombok: bool,
    /// Lombok before 1.18.38 copies an annotation onto what it writes with the annotation's own name and arguments, and
    /// gives them the position of the written member: Error Prone then reads them there.
    pub lombok_shares_annotations: bool,
    /// The javac option `-XDandroidCompatible=true` is set.
    pub android_compatible: bool,
    /// The sources are test code only: see `Options::test_only`.
    pub test_only: bool,
    pub reflective_writes: HashSet<String>,
    /// The packages of the modules on the module path whose `module-info` carries an annotation named `NullMarked`.
    null_marked_packages: HashSet<String>,
    /// The `NullMarked` and `NullUnmarked` bits of the `module-info.java` among the sources.
    pub module_flags: u32,
    /// The Java source level of the compile: `--release`, else the JDK's own.
    pub source_level: u32,
}

/// The class names of an archive, with where each one is.
fn archive_classes(path: &Path) -> Archived {
    let Ok(file) = std::fs::File::open(path) else {
        return Archived::default();
    };
    let Ok(mut archive) = zip::ZipArchive::new(std::io::BufReader::new(file)) else {
        return Archived::default();
    };
    let mut versioned = Vec::new();
    let mut manifests = Vec::new();
    let named: Vec<(String, usize)> = (0..archive.len())
        .filter_map(|position| {
            let name = archive.name_for_index(position)?.ok()?;
            if name.eq_ignore_ascii_case("META-INF/MANIFEST.MF") {
                manifests.push(position);
            }
            let inner = name.strip_suffix(".class")?;
            if inner.ends_with("module-info") {
                return None;
            }
            if name.contains("META-INF/versions") {
                versioned.push(position);
                return None;
            }
            Some((
                classfile::dotted(inner.strip_prefix("classes/").unwrap_or(inner)),
                position,
            ))
        })
        .collect();
    let manifest_path = manifests.into_iter().any(|position| {
        let mut text = Vec::new();
        archive
            .by_index(position)
            .is_ok_and(|mut entry| entry.read_to_end(&mut text).is_ok())
            && super::manifest::names_more_entries(path, &text)
    });
    let shared = Arc::new(Mutex::new(archive));
    Archived {
        versioned: versioned
            .into_iter()
            .map(|position| Stored::new(Origin::Archive(shared.clone(), position)))
            .collect(),
        classes: named
            .into_iter()
            .map(|(name, position)| (name.into(), Stored::new(Origin::Archive(shared.clone(), position))))
            .collect(),
        manifest_path,
        by_name: OnceLock::new(),
    }
}

/// The class files of a JDK's `lib/modules`; none when it cannot be read.
fn image_classes(path: &Path) -> Archived {
    let Some(opened) = super::jimage::classes(path) else {
        return Archived::default();
    };
    let classes = opened
        .entries
        .iter()
        .map(|entry| {
            (
                classfile::dotted(&entry.name).into(),
                Stored::new(Origin::Image(opened.image.clone(), entry.offset, entry.size)),
            )
        })
        .collect();
    Archived {
        classes,
        ..Archived::default()
    }
}

/// What a class path entry holds: its classes, the class files under `META-INF/versions` of a multi-release jar,
/// and whether its manifest names more entries with `Class-Path`. The index reads neither of the last two.
#[derive(Default)]
struct Archived {
    classes: Vec<(Arc<str>, Arc<Stored>)>,
    versioned: Vec<Arc<Stored>>,
    manifest_path: bool,
    by_name: OnceLock<ByName>,
}

/// The classes `ct.sym` keeps for one release: `<releases>/<module>/<package path>/<Class>.sig`, where the
/// first folder is named by one character per release it holds for (`8`, `9`, `A` for 10, `B` for 11 and on).
fn release_classes(path: &Path, release: u32) -> Vec<(Arc<str>, Arc<Stored>)> {
    let Some(letter) = char::from_digit(release, 36).map(|letter| letter.to_ascii_uppercase()) else {
        return Vec::new();
    };
    let Ok(file) = std::fs::File::open(path) else {
        return Vec::new();
    };
    let Ok(archive) = zip::ZipArchive::new(std::io::BufReader::new(file)) else {
        return Vec::new();
    };
    let named: Vec<(String, usize)> = (0..archive.len())
        .filter_map(|position| {
            let name = archive.name_for_index(position)?.ok()?;
            let (releases, rest) = name.split_once('/')?;
            let (_, inner) = rest.split_once('/')?;
            let inner = inner.strip_suffix(".sig")?;
            (releases.contains(letter) && !inner.ends_with("module-info")).then(|| (classfile::dotted(inner), position))
        })
        .collect();
    let shared = Arc::new(Mutex::new(archive));
    named
        .into_iter()
        .map(|(name, position)| (name.into(), Stored::new(Origin::Archive(shared.clone(), position))))
        .collect()
}

/// The packages that hold the class files of a folder or an archive, versioned entries left out.
fn entry_packages(path: &Path) -> HashSet<String> {
    let names: Vec<String> = if path.is_dir() {
        walkdir::WalkDir::new(path)
            .into_iter()
            .filter_map(Result::ok)
            .filter_map(|entry| {
                entry
                    .path()
                    .strip_prefix(path)
                    .ok()
                    .map(|inner| inner.to_string_lossy().replace(std::path::MAIN_SEPARATOR, "/"))
            })
            .collect()
    } else {
        let Some(archive) = std::fs::File::open(path)
            .ok()
            .and_then(|file| zip::ZipArchive::new(std::io::BufReader::new(file)).ok())
        else {
            return HashSet::new();
        };
        (0..archive.len())
            .filter_map(|position| archive.name_for_index(position)?.ok().map(|name| name.to_string()))
            .collect()
    };
    names
        .iter()
        .filter_map(|name| {
            let inner = name.strip_prefix("classes/").unwrap_or(name);
            let inner = inner
                .strip_prefix("META-INF/versions/")
                .and_then(|rest| rest.split_once('/'))
                .map_or(inner, |(_, rest)| rest);
            (inner.ends_with(".class") && !inner.starts_with("META-INF/")).then_some(inner)
        })
        .filter_map(|name| name.rsplit_once('/').map(|(package, _)| package.replace('/', ".")))
        .collect()
}

/// The module declaration of a jar or a jmod as javac reads it for a release: in a multi-release jar the newest
/// version not above the release, else the one at the root.
fn module_declaration(path: &Path, release: u32) -> Option<Vec<u8>> {
    let file = std::fs::File::open(path).ok()?;
    let mut archive = zip::ZipArchive::new(std::io::BufReader::new(file)).ok()?;
    let versioned = (0..archive.len())
        .filter_map(|position| {
            archive
                .name_for_index(position)?
                .ok()?
                .strip_prefix("META-INF/versions/")?
                .strip_suffix("/module-info.class")?
                .parse::<u32>()
                .ok()
        })
        .filter(|version| *version <= release)
        .max()
        .map(|version| format!("META-INF/versions/{version}/module-info.class"));
    let name = versioned
        .into_iter()
        .chain(["module-info.class".to_string(), "classes/module-info.class".to_string()])
        .find(|name| archive.index_for_name(name).is_some())?;
    let mut entry = archive.by_name(&name).ok()?;
    let mut bytes = Vec::new();
    entry.read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

fn folder_classes(path: &Path) -> Vec<(Arc<str>, Arc<Stored>)> {
    walkdir::WalkDir::new(path)
        .into_iter()
        .filter_map(Result::ok)
        .map(|entry| entry.into_path())
        .filter(|file| file.extension().is_some_and(|e| e == "class"))
        .filter_map(|file| {
            let inner = file.strip_prefix(path).ok()?.with_extension("");
            let name = classfile::dotted(&inner.to_string_lossy().replace(std::path::MAIN_SEPARATOR, "/"));
            (!name.ends_with("module-info")).then(|| (name.into(), Stored::new(Origin::File(file))))
        })
        .collect()
}

fn read_bytes(origin: &Origin) -> Option<Vec<u8>> {
    let bytes = match origin {
        Origin::File(path) => std::fs::read(path).ok()?,
        Origin::Image(image, offset, size) => image.read(*offset, *size)?,
        Origin::Archive(archive, position) => {
            let mut archive = archive.lock().ok()?;
            let mut entry = archive.by_index(*position).ok()?;
            let mut bytes = Vec::with_capacity(entry.size().min(1 << 24) as usize);
            entry.read_to_end(&mut bytes).ok()?;
            bytes
        }
    };
    Some(bytes)
}

/// Whether a class file may hold a `@GuardedBy` annotation of one of the kinds Error Prone reads.
/// The archive an origin is in, as a key.
fn archive_key(origin: &Origin) -> Option<usize> {
    match origin {
        Origin::Archive(archive, _) => Some(Arc::as_ptr(archive) as usize),
        Origin::Image(image, ..) => Some(Arc::as_ptr(image) as usize),
        Origin::File(_) => None,
    }
}

/// Whether the bytes hold `InlineMe;`, `RestrictedApi;`, `/Immutable;` or `/ImmutableTypeParameter;`, the end of a
/// descriptor of such an annotation.
fn mentions_marks(bytes: &[u8]) -> bool {
    const MARKS: [&[u8]; 4] = [b"InlineMe", b"RestrictedApi", b"/Immutable", b"/ImmutableTypeParameter"];
    bytes
        .iter()
        .enumerate()
        .any(|(at, byte)| *byte == b';' && MARKS.iter().any(|mark| bytes[..at].ends_with(mark)))
}

const RESTRICTED_API: &str = "com.google.errorprone.annotations.RestrictedApi";

/// The simple name of a class as the index names it, without an outer class or a binary name's `$` part.
pub fn simple_name(class: &str) -> &str {
    let last = class.rsplit('.').next().unwrap_or(class);
    last.rsplit('$').next().unwrap_or(last)
}

/// The names of the methods and constructors in the sources or on the class path that carry an annotation some
/// check looks for, as the calls to them spell them.
#[derive(Default)]
pub struct Marked {
    /// For an annotation named `InlineMe`: the method's name, or the simple name of the constructor's class, which an
    /// implicit or explicit `super(...)` call's class names in its `extends` clause.
    pub inline_me: HashSet<String>,
    /// For `@RestrictedApi`: the method's name, or `new ` and the simple name of a constructor's class.
    pub restricted: HashSet<String>,
    /// For `Immutable`: the simple names of the classes with an `@ImmutableTypeParameter`, and the names of the methods
    /// (for a constructor, the simple name of its class) with one.
    pub immutable_uses: HashSet<String>,
    /// Some interface carries `@Immutable` or has an `@ImmutableTypeParameter`: a lambda or method reference may
    /// implement it.
    pub immutable_interface: bool,
}

impl Marked {
    fn add(&mut self, class: &ClassInfo) {
        let last = class.name.rsplit('.').next().unwrap_or_default();
        if !class.immutable_parameters.is_empty() {
            self.immutable_uses.insert(simple_name(&class.name).to_string());
        }
        self.immutable_interface |= class.is_interface
            && (class.flags & super::model::flag::IMMUTABLE != 0 || !class.immutable_parameters.is_empty());
        for method in &class.methods {
            if !method.detail.immutable_type_parameters.is_empty() {
                self.immutable_uses.insert(if method.name == "<init>" {
                    simple_name(&class.name).to_string()
                } else {
                    method.name.clone()
                });
            }
            if method.detail.kept.iter().any(|kept| kept.name == RESTRICTED_API) {
                self.restricted.insert(if method.name == "<init>" {
                    format!("new {}", simple_name(&class.name))
                } else {
                    method.name.clone()
                });
            }
            if !method
                .detail
                .annotations
                .iter()
                .any(|name| name.rsplit(['.', '$']).next() == Some("InlineMe"))
            {
                continue;
            }
            if method.name != "<init>" {
                self.inline_me.insert(method.name.clone());
                continue;
            }
            self.inline_me.insert(last.to_string());
            self.inline_me.extend(
                last.split('$')
                    .map(|part| part.trim_start_matches(|c: char| c.is_ascii_digit()).to_string()),
            );
        }
    }
}

fn mentions_guard(bytes: &[u8]) -> bool {
    bytes.windows(10).any(|window| window == b"GuardedBy;")
}

/// Packages of the JDK itself, which holds no such annotation: not worth reading.
fn jdk_class(name: &str) -> bool {
    [
        "java.",
        "jdk.",
        "sun.",
        "com.sun.",
        "javax.swing.",
        "javax.xml.",
        "org.w3c.",
        "org.xml.",
    ]
    .iter()
    .any(|prefix| name.starts_with(prefix))
}

fn anonymous(name: &str) -> bool {
    name.rsplit('.')
        .next()
        .is_some_and(|last| last.chars().next().is_some_and(|c| c.is_ascii_digit()))
}

fn listings(entries: &[PathBuf], jdk: bool) -> Vec<Arc<Archived>> {
    let listed = |entry: &PathBuf| match () {
        _ if entry.is_dir() => entries::listed(entry, Kind::Folder, jdk, || Archived {
            classes: folder_classes(entry),
            ..Archived::default()
        }),
        _ if jdk && entry.file_name().is_some_and(|name| name == "modules") => {
            entries::listed(entry, Kind::Image, jdk, || image_classes(entry))
        }
        _ => entries::listed(entry, Kind::Archive, jdk, || archive_classes(entry)),
    };
    entries.par_iter().map(listed).collect()
}

impl TypeIndex {
    /// Entries are jars, jmods or class folders. Earlier entries win, like a class path.
    pub fn load_binaries(&mut self, entries: &[PathBuf]) {
        let loaded = listings(entries, false);
        self.classes
            .own
            .reserve(loaded.iter().map(|archived| archived.classes.len()).sum());
        for (archived, entry) in loaded.iter().zip(entries) {
            let visible = self.in_view(entry);
            self.versioned.extend(archived.versioned.iter().cloned());
            self.manifest_paths |= archived.manifest_path;
            for (name, stored) in archived.classes.iter().filter(|(name, _)| !anonymous(name)) {
                if self.classes.contains_key(name) {
                    // SpotBugs loads the name from the first entry it can see, so that declaration replaces a hidden
                    // one that won on the compile class path.
                    if visible && self.hidden.remove(&**name) {
                        self.classes.own.insert(name.clone(), Slot::Later(stored.clone()));
                    }
                } else {
                    if !visible {
                        self.hidden.insert(name.to_string());
                    }
                    self.classes.own.insert(name.clone(), Slot::Later(stored.clone()));
                    self.binary_classes += 1;
                }
            }
        }
    }

    /// The JDK's own modules, loaded after the class path: a name of the class path wins, unless it is hidden.
    pub fn load_jdk(&mut self, entries: &[PathBuf]) {
        let loaded = listings(entries, true);
        self.jdk_archives.extend(
            loaded
                .iter()
                .filter_map(|archived| archive_key(&archived.classes.first()?.1.origin)),
        );
        self.under(class_names::merged(loaded));
    }

    /// Sets the entries SpotBugs can load; call before `load_binaries`. Entries given to `load_binaries` that are not
    /// among them hide the classes they win. Matching is by canonical path, with the literal path as fallback.
    pub fn set_view(&mut self, entries: &[PathBuf]) {
        self.view = Some(entries.iter().map(|entry| canonical_or_literal(entry)).collect());
    }

    fn in_view(&self, entry: &Path) -> bool {
        self.view
            .as_ref()
            .is_none_or(|view| view.contains(&canonical_or_literal(entry)) || view.contains(entry))
    }

    /// Puts the JDK's classes, whose names every request shares, under the ones loaded so far. A hidden entry's
    /// declaration gives way to the JDK's, which SpotBugs loads.
    fn under(&mut self, archived: Arc<Archived>) {
        let shared = &archived.classes;
        self.hidden.retain(|name| match archived.position(name) {
            Some(at) => {
                self.classes
                    .own
                    .insert(shared[at].0.clone(), Slot::Later(shared[at].1.clone()));
                false
            }
            None => true,
        });
        self.binary_classes += archived.names().len();
        self.classes.jdk = Some(archived);
    }

    /// Notes the packages of each module on the module path whose declaration carries an annotation named
    /// `NullMarked`: NullAway takes the code of such a module as checked, unless its package is `@NullUnmarked`.
    pub fn load_modules(&mut self, entries: &[PathBuf]) {
        use super::model::flag;
        for entry in entries {
            let declaration = if entry.is_dir() {
                std::fs::read(entry.join("module-info.class")).ok()
            } else {
                module_declaration(entry, self.source_level)
            };
            if declaration
                .and_then(|bytes| classfile::parse(&bytes))
                .is_some_and(|module| module.flags & flag::NULL_MARKED != 0)
            {
                self.null_marked_packages.extend(entry_packages(entry));
            }
        }
    }

    /// Loads the JDK library as one older release had it. False when the file does not hold that release.
    pub fn load_release(&mut self, signatures: &Path, release: u32) -> bool {
        let listed = entries::listed(signatures, Kind::Release(release), true, || Archived {
            classes: release_classes(signatures, release),
            ..Archived::default()
        });
        if listed.classes.is_empty() {
            return false;
        }
        self.jdk_archives.extend(archive_key(&listed.classes[0].1.origin));
        self.under(listed);
        true
    }

    pub fn put(&mut self, class: ClassInfo) {
        self.hidden.remove(&class.name);
        self.classes.own.insert(class.name.as_str().into(), Slot::Ready(class));
    }

    /// Whether SpotBugs can load the class: known, and not hidden.
    pub fn seen(&self, name: &str) -> bool {
        self.classes.contains_key(name) && !self.hidden.contains(name)
    }

    #[cfg(test)]
    pub(super) fn hide(&mut self, name: &str) {
        self.hidden.insert(name.to_string());
    }

    /// Whether SpotBugs cannot see some ancestor of the class, or the class itself: it then skips checks that need
    /// the whole hierarchy. Always false without a view.
    pub fn touches_hidden(&self, name: &str) -> bool {
        !self.hidden.is_empty()
            && self
                .lineage_seen(name)
                .iter()
                .any(|ancestor| self.hidden.contains(ancestor))
    }

    /// `get` for the SpotBugs view: `None` for a hidden class.
    pub fn get_seen(&self, name: &str) -> Option<&ClassInfo> {
        if self.hidden.contains(name) {
            None
        } else {
            self.get(name)
        }
    }

    /// Whether a module on the module path marks the package `@NullMarked`.
    pub fn module_marked(&self, package: &str) -> bool {
        self.null_marked_packages.contains(package)
    }

    /// Whether the class comes from a source file of this run, not from the class path.
    pub fn from_source(&self, name: &str) -> bool {
        matches!(self.classes.get(name), Some(Known::Ready(_)))
    }

    /// Whether a class from the run's sources names `class` as its superclass.
    pub fn extended_in_sources(&self, class: &str) -> bool {
        self.classes
            .own
            .values()
            .any(|slot| matches!(slot, Slot::Ready(info) if info.superclass.as_deref() == Some(class)))
    }

    /// The names of the member classes declared directly in a class, in no particular order.
    pub fn nested(&self, outer: &str) -> Vec<String> {
        let prefix = format!("{outer}.");
        self.classes
            .keys()
            .filter(|name| {
                name.strip_prefix(prefix.as_str())
                    .is_some_and(|rest| !rest.contains('.'))
            })
            .map(ToString::to_string)
            .collect()
    }

    /// The class file the index would read for a binary name with dots, from its jar or folder.
    pub fn class_bytes(&self, name: &str) -> Option<Vec<u8>> {
        match self.classes.get(name)? {
            Known::Later(stored) => read_bytes(&stored.origin),
            Known::Ready(_) => None,
        }
    }

    pub fn get(&self, name: &str) -> Option<&ClassInfo> {
        match self.classes.get(name)? {
            Known::Ready(class) => Some(class),
            Known::Later(stored) => stored.parse(|| read_bytes(&stored.origin)),
        }
    }

    /// Whether NullAway takes the code of a class as checked. `listed` says that the configured packages hold
    /// the class. A top-level class counts when its package is listed or carries `@NullMarked`, unless the
    /// package carries `@NullUnmarked`, or when the class itself carries `@NullMarked`; `@NullUnmarked` on the
    /// class switches it off. A member class follows the class around it unless it carries one of the two.
    pub fn null_checked(&self, name: &str, listed: bool) -> bool {
        if let Some(known) = self.checked.read().ok().and_then(|known| known.get(name).copied()) {
            return known;
        }
        let found = self.read_null_checked(name, listed);
        if self.settled
            && let Ok(mut known) = self.checked.write()
        {
            known.insert(name.to_string(), found);
        }
        found
    }

    fn read_null_checked(&self, name: &str, listed: bool) -> bool {
        use super::model::flag;
        let Some(package) = self.get(name).map(|class| class.package.as_str()) else {
            return listed;
        };
        let flags_of = |class: &str| self.get(class).map_or(0, |info| info.flags);
        let start = if package.is_empty() { 0 } else { package.len() + 1 };
        let mut end = name[start..].find('.').map_or(name.len(), |dot| start + dot);
        let on_package = flags_of(&format!("{package}.package-info"));
        let on_top = flags_of(&name[..end]);
        let marked = on_package & flag::NULL_MARKED != 0 || self.null_marked_packages.contains(package);
        let by_package = (listed || marked) && on_package & flag::NULL_UNMARKED == 0;
        let mut checked = on_top & flag::NULL_UNMARKED == 0 && (by_package || on_top & flag::NULL_MARKED != 0);
        while end < name.len() {
            end = name[end + 1..].find('.').map_or(name.len(), |dot| end + 1 + dot);
            let flags = flags_of(&name[..end]);
            if flags & flag::NULL_UNMARKED != 0 {
                checked = false;
            } else if flags & flag::NULL_MARKED != 0 {
                checked = true;
            }
        }
        checked
    }

    /// The member classes, at any depth, of the listed classes.
    pub fn nested_in(&self, outers: &HashSet<String>) -> Vec<String> {
        self.classes
            .keys()
            .filter(|name| {
                name.rsplit_once('.')
                    .is_some_and(|(outer, _)| outers.contains(outer) || self.nested_of(outer, outers))
            })
            .map(ToString::to_string)
            .collect()
    }

    fn nested_of(&self, name: &str, outers: &HashSet<String>) -> bool {
        name.rsplit_once('.').is_some_and(|(outer, _)| {
            outers.contains(outer) || (self.classes.contains_key(outer) && self.nested_of(outer, outers))
        })
    }

    pub fn has(&self, name: &str) -> bool {
        self.classes.contains_key(name)
    }

    /// The class and every supertype, nearest first. Unknown supertypes are still listed by name.
    /// Tells the index that no class will be added or replaced any more.
    pub fn settle(&mut self) {
        self.settled = true;
    }

    /// The class and everything it extends or implements, nearest first.
    pub fn lineage(&self, name: &str) -> std::sync::Arc<Vec<String>> {
        self.lineage_in(name, false)
    }

    /// `lineage` for the SpotBugs view: a hidden class is listed by name and not expanded, like an unknown one.
    pub fn lineage_seen(&self, name: &str) -> std::sync::Arc<Vec<String>> {
        self.lineage_in(name, true)
    }

    pub(super) fn settled(&self) -> bool {
        self.settled
    }

    fn lineage_in(&self, name: &str, view: bool) -> std::sync::Arc<Vec<String>> {
        if !self.settled {
            return std::sync::Arc::new(self.walk_up(name, view));
        }
        let cache = if view { &self.lineages_seen } else { &self.lineages };
        if let Some(known) = cache.read().ok().and_then(|known| known.get(name).cloned()) {
            return known;
        }
        let found = std::sync::Arc::new(self.walk_up(name, view));
        if let Ok(mut known) = cache.write() {
            known.insert(name.to_string(), found.clone());
        }
        found
    }

    fn walk_up(&self, name: &str, view: bool) -> Vec<String> {
        let mut seen = FxHashSet::default();
        let mut queue = std::collections::VecDeque::from([name.to_string()]);
        let mut order = Vec::new();
        if name.contains('&') {
            seen.insert(name.to_string());
            order.push(name.to_string());
            queue = name.split('&').map(str::to_string).collect();
        }
        while let Some(current) = queue.pop_front() {
            if !seen.insert(current.clone()) {
                continue;
            }
            if let Some(class) = if view {
                self.get_seen(&current)
            } else {
                self.get(&current)
            } {
                queue.extend(class.superclass.iter().cloned());
                queue.extend(class.interfaces.iter().cloned());
                if class.superclass.is_none() && current != OBJECT {
                    queue.push_back(OBJECT.to_string());
                }
            }
            order.push(current);
        }
        order
    }

    pub fn is_subtype(&self, name: &str, of: &str) -> bool {
        if of.contains('&') && name != of {
            return of.split('&').all(|part| self.is_subtype(name, part));
        }
        name == of || of == "java.lang.Object" || self.lineage(name).iter().any(|ancestor| ancestor == of)
    }

    /// `is_subtype` for the SpotBugs view: an ancestor behind a hidden class is not reached.
    pub fn is_subtype_seen(&self, name: &str, of: &str) -> bool {
        if of.contains('&') && name != of {
            return of.split('&').all(|part| self.is_subtype_seen(name, part));
        }
        name == of || of == "java.lang.Object" || self.lineage_seen(name).iter().any(|ancestor| ancestor == of)
    }

    /// The type a declaration stands for: a generic class with a wildcard for each parameter, so it does not read as raw.
    pub fn declared(&self, name: &str) -> Type {
        Type::Class(
            name.to_string(),
            vec![Type::Wildcard; self.get(name).map_or(0, |info| info.type_parameters.len())],
        )
    }

    /// Whether a member of the declaring class is reached through a raw type from the owner: the owner is raw, or a
    /// class on the way up names its parent without type arguments. PMD erases the types of such members.
    pub fn seen_raw(&self, owner: &Type, declaring: &str) -> bool {
        let Type::Class(name, given) = owner else { return false };
        let Some(target) = self.get(declaring).filter(|target| !target.type_parameters.is_empty()) else {
            return false;
        };
        let raw = given.is_empty() && self.generic(name);
        self.plain_path(name, raw, (declaring, target.is_interface), &mut HashSet::new()) == Some(false)
    }

    /// Whether the first way up to the class, superclass first, keeps its type arguments at every step.
    fn plain_path(&self, name: &str, erased: bool, target: (&str, bool), dead: &mut HashSet<String>) -> Option<bool> {
        if name == target.0 {
            return Some(!erased);
        }
        let info = self.get(name).filter(|_| dead.insert(name.to_string()))?;
        let parents = info
            .superclass
            .iter()
            .chain(info.interfaces.iter().filter(|_| target.1));
        for parent in parents {
            let bare = info
                .generic_supers
                .iter()
                .find(|above| above.name() == *parent)
                .is_none_or(|above| matches!(above, Type::Class(_, given) if given.is_empty()));
            let found = self.plain_path(parent, erased || (bare && self.generic(parent)), target, dead);
            if found.is_some() {
                return found;
            }
        }
        None
    }

    /// The generic type of each component of a record, in order.
    pub fn record_components(&self, class: &str) -> Option<Vec<Type>> {
        self.get(class)?.record_components.clone()
    }

    /// A field the class declares or inherits. A field without a visibility modifier is only inherited inside its package.
    pub fn field(&self, class: &str, name: &str) -> Option<(&ClassInfo, &Field)> {
        let package = self.get(class).map(|own| own.package.as_str());
        let inherited = |info: &ClassInfo, field: &Field| {
            let open =
                info.is_interface || field.flags & (super::model::flag::PUBLIC | super::model::flag::PROTECTED) != 0;
            !field.is_private && (open || package.is_none_or(|package| package == info.package))
        };
        self.lineage(class)
            .iter()
            .filter_map(|ancestor| self.get(ancestor))
            .find_map(|info| {
                info.fields
                    .iter()
                    .find(|field| field.name == name && (info.name == class || inherited(info, field)))
                    .map(|field| (info, field))
            })
    }

    /// Whether a field read through that class is a compile-time constant. PMD takes more for a constant when the
    /// field is declared in the file that reads it (`near` tells): any type, and arrays written in braces.
    pub fn constant_field(
        &self,
        class: &str,
        name: &str,
        near: &dyn Fn(&str) -> bool,
        strict: bool,
        depth: usize,
    ) -> bool {
        let Some((info, field)) = self.field(class, name) else {
            // A constant of a class around this one.
            return class
                .rsplit_once('.')
                .is_some_and(|(outer, _)| self.has(outer) && self.constant_field(outer, name, near, strict, depth));
        };
        let Some(uses) = &field.fixed else { return false };
        let strict = strict || !near(&info.name);
        depth < 12
            && (field.strict || !strict)
            && uses.iter().all(|(owner, used)| {
                self.constant_field(
                    if owner.is_empty() { &info.name } else { owner },
                    used,
                    near,
                    strict,
                    depth + 1,
                )
            })
    }

    fn bindings(&self, info: &ClassInfo, arguments: &[Type]) -> HashMap<String, Type> {
        if info.type_parameters.is_empty() {
            return HashMap::new();
        }
        let raw = arguments.len() != info.type_parameters.len();
        let given = |position: usize| {
            arguments
                .get(position)
                .filter(|given| !raw && **given != Type::Wildcard)
        };
        let written: HashMap<String, Type> = info
            .type_parameters
            .iter()
            .enumerate()
            .filter_map(|(position, (name, _))| given(position).map(|given| (name.clone(), given.clone())))
            .collect();
        let unwritten: HashMap<String, Type> = info
            .type_parameters
            .iter()
            .filter(|(name, _)| !written.contains_key(name))
            .map(|(name, _)| (name.clone(), Type::Wildcard))
            .collect();
        info.type_parameters
            .iter()
            .enumerate()
            .map(|(position, (name, bound))| {
                // A wildcard stands for the bound of its parameter, which may name the other parameters:
                // `Assert<?, E>` with `SELF extends Assert<SELF, E>` is an `Assert<?, E>` of the written `E`.
                let filled = match (given(position), info.written_bounds.get(position)) {
                    (Some(given), _) => given.clone(),
                    (None, Some(Type::Class(owner, bounds))) if !written.is_empty() && !bounds.is_empty() => {
                        Type::Class(owner.clone(), bounds.clone())
                            .substitute(&written)
                            .substitute(&unwritten)
                    }
                    // A bound written with type arguments is not a raw type, whatever the arguments are.
                    (None, Some(Type::Class(owner, bounds))) if !bounds.is_empty() => {
                        Type::Class(owner.clone(), vec![Type::Wildcard; bounds.len()])
                    }
                    _ => bound.clone(),
                };
                (name.clone(), filled)
            })
            .collect()
    }

    /// `seen` holds the classes already walked through: supertypes that go round would otherwise be walked once per
    /// path, which doubles with every step.
    fn arguments_at(
        &self,
        name: &str,
        arguments: &[Type],
        target: &str,
        bounded: bool,
        depth: u8,
        seen: &mut HashSet<String>,
    ) -> Option<Vec<Type>> {
        if name.contains('&') && name != target {
            return name
                .split('&')
                .find_map(|part| self.arguments_at(part, &[], target, bounded, depth + 1, seen));
        }
        let info = self.get(name);
        let map = info.map(|info| self.bindings(info, arguments)).unwrap_or_default();
        if name == target {
            return Some(match info {
                Some(info) => info
                    .type_parameters
                    .iter()
                    .map(|(parameter, _)| map[parameter].clone())
                    .collect(),
                None => arguments.to_vec(),
            });
        }
        if depth > 24 || !seen.insert(name.to_string()) {
            return None;
        }
        info.map(|info| info.supers(bounded))?
            .iter()
            .find_map(|ancestor| match ancestor.substitute(&map) {
                Type::Class(next, given) => self.arguments_at(&next, &given, target, bounded, depth + 1, seen),
                _ => None,
            })
    }

    /// The access flags of a field the class itself declares.
    pub fn declared_flags(&self, class: &str, field: &str) -> Option<u32> {
        let info = self.get(class)?;
        info.fields
            .iter()
            .find(|declared| declared.name == field)
            .map(|declared| declared.flags)
    }

    /// Whether the field the name stands for in the class carries one of the access flags.
    pub fn field_has(&self, class: &str, field: &str, wanted: u32) -> bool {
        self.field(class, field)
            .is_some_and(|(_, field)| field.flags & wanted != 0)
    }

    /// The type arguments a type has when seen as one of its supertypes: ArrayList<String> as Iterable gives [String].
    pub fn arguments_as(&self, kind: &Type, target: &str) -> Option<Vec<Type>> {
        match kind {
            Type::Class(name, arguments) => self.arguments_at(name, arguments, target, false, 0, &mut HashSet::new()),
            _ => None,
        }
    }

    /// `arguments_as` with the bounded wildcards the supertypes on the way are written with.
    pub fn declared_arguments_as(&self, kind: &Type, target: &str) -> Option<Vec<Type>> {
        match kind {
            Type::Class(name, arguments) => self.arguments_at(name, arguments, target, true, 0, &mut HashSet::new()),
            _ => None,
        }
    }

    /// `interface_map` with the bounded wildcards the supertypes on the way are written with.
    pub fn declared_map(&self, receiver: &Type, declaring: &str) -> HashMap<String, Type> {
        let Some(info) = self.get(declaring) else {
            return HashMap::new();
        };
        self.bindings(
            info,
            &self.declared_arguments_as(receiver, declaring).unwrap_or_default(),
        )
    }

    /// What the type parameters of `declaring` stand for when a member is used through `receiver`.
    /// `member_map` without the type parameters of the classes around `declaring`: for an interface, which never sees
    /// them, so a variable in the receiver's arguments stays the caller's own.
    pub fn interface_map(&self, receiver: &Type, declaring: &str) -> HashMap<String, Type> {
        let Some(info) = self.get(declaring) else {
            return HashMap::new();
        };
        self.bindings(info, &self.arguments_as(receiver, declaring).unwrap_or_default())
    }

    pub fn member_map(&self, receiver: &Type, declaring: &str) -> HashMap<String, Type> {
        let Some(info) = self.get(declaring) else {
            return HashMap::new();
        };
        let arguments = self.arguments_as(receiver, declaring).unwrap_or_default();
        let mut map = self.bindings(info, &arguments);
        // An inner class also sees the type parameters of the classes around it; those stand for their bounds here.
        let mut around: HashMap<String, Type> = HashMap::new();
        for start in [receiver.name(), declaring.to_string()] {
            let mut outer = start.as_str();
            while let Some((parent, _)) = outer.rsplit_once('.') {
                for (name, bound) in self
                    .get(parent)
                    .map(|info| info.type_parameters.as_slice())
                    .unwrap_or_default()
                {
                    around.entry(name.clone()).or_insert_with(|| bound.clone());
                }
                outer = parent;
            }
        }
        if !around.is_empty() {
            for kind in map.values_mut() {
                if kind.mentions_variable() {
                    *kind = kind.substitute(&around);
                }
            }
            for (name, bound) in around {
                map.entry(name).or_insert(bound);
            }
        }
        map
    }

    pub fn generic(&self, name: &str) -> bool {
        self.get(name).is_some_and(|info| !info.type_parameters.is_empty())
    }

    /// The single abstract method of a functional interface.
    pub fn functional_method(&self, interface: &str) -> Option<(&ClassInfo, &Method)> {
        let mut seen: Vec<(&ClassInfo, &Method)> = Vec::new();
        self.get(interface).filter(|info| info.is_interface)?;
        for ancestor in self.lineage(interface).iter() {
            let Some(info) = self.get(ancestor).filter(|info| info.is_interface) else {
                continue;
            };
            for method in &info.methods {
                let inherited = matches!(method.name.as_str(), "equals" | "hashCode" | "toString");
                let same = |other: &Method| {
                    other.parameters.len() == method.parameters.len()
                        && (0..method.parameters.len()).all(|at| {
                            other.parameters[at] == method.parameters[at]
                                || [other, method]
                                    .iter()
                                    .any(|one| one.generic_parameters.get(at).is_some_and(Type::mentions_variable))
                        })
                };
                let known = seen
                    .iter()
                    .any(|(from, other)| !std::ptr::eq(*from, info) && other.name == method.name && same(other));
                if !inherited && !known {
                    seen.push((info, method));
                }
            }
        }
        let mut open = seen.into_iter().filter(|(_, method)| method.is_abstract);
        let only = open.next()?;
        open.next().is_none().then_some(only)
    }

    /// `superclasses` for the SpotBugs view: the chain stops after a hidden class, which is its last entry.
    pub fn superclasses_seen(&self, class: &str) -> Vec<String> {
        let mut chain = Vec::new();
        let mut current = Some(class.to_string());
        while let Some(name) = current.filter(|name| !chain.contains(name)) {
            current = self.get_seen(&name).and_then(|info| info.superclass.clone());
            chain.push(name);
        }
        chain
    }

    pub fn superclasses(&self, class: &str) -> Vec<String> {
        let mut chain = Vec::new();
        let mut current = Some(class.to_string());
        while let Some(name) = current.filter(|name| !chain.contains(name)) {
            current = self.get(&name).and_then(|info| info.superclass.clone());
            chain.push(name);
        }
        chain
    }

    /// Superclasses first, then interfaces: a class method wins over an interface one.
    fn member_order(&self, class: &str) -> Vec<String> {
        let mut chain = Vec::new();
        let mut current = Some(class.to_string());
        while let Some(name) = current.filter(|name| !chain.contains(name)) {
            current = self.get(&name).and_then(|info| info.superclass.clone());
            chain.push(name);
        }
        if !chain.iter().any(|name| name == OBJECT) {
            chain.push(OBJECT.to_string());
        }
        let rest: Vec<String> = self
            .lineage(class)
            .iter()
            .filter(|name| !chain.contains(name))
            .cloned()
            .collect();
        chain.extend(rest);
        chain
    }

    /// Methods of that name with the nearest declaration of each parameter list first.
    pub fn methods(&self, class: &str, name: &str) -> Vec<(&ClassInfo, &Method)> {
        let mut found: Vec<(&ClassInfo, &Method)> = Vec::new();
        for ancestor in self.member_order(class) {
            let Some(info) = self.get(&ancestor) else { continue };
            let hidden =
                |method: &Method| info.name != class && (method.is_private || (info.is_interface && method.is_static));
            for method in info
                .methods
                .iter()
                .filter(|method| method.name == name && !hidden(method))
            {
                if !found.iter().any(|(_, other)| other.parameters == method.parameters) {
                    found.push((info, method));
                }
            }
        }
        found
    }

    /// Whether a known class below `class`, from the run's sources or already read from the class path, declares
    /// an instance method of that name and parameter count. A record declares `equals`, `hashCode` and `toString`.
    pub fn overridden_in_sources(&self, class: &str, name: &str, parameters: usize) -> bool {
        if !self.settled {
            let found = self.declaring_in_sources();
            return found
                .get(&(name.to_string(), parameters))
                .is_some_and(|found| self.overrides(found, class));
        }
        let declaring = self.declaring.get_or_init(|| self.declaring_in_sources());
        declaring
            .get(&(name.to_string(), parameters))
            .is_some_and(|found| self.overrides(found, class))
    }

    /// Whether a class of the run's sources below `class` compares by value: it declares `equals` or inherits it from
    /// a class, which `overridden_in_sources` does not see when that class is not below `class` itself.
    pub fn compared_by_value_in_sources(&self, class: &str) -> bool {
        if !self.settled {
            return self.overrides(&self.value_classes_in_sources(), class);
        }
        self.overrides(
            self.value_classes.get_or_init(|| self.value_classes_in_sources()),
            class,
        )
    }

    fn value_classes_in_sources(&self) -> Vec<String> {
        let ready = self.classes.own.values().filter_map(|slot| {
            if let Slot::Ready(class) = slot {
                Some(class)
            } else {
                None
            }
        });
        ready
            .filter(|class| super::identity::inherits_equals(self, &class.name))
            .map(|class| class.name.clone())
            .collect()
    }

    fn overrides(&self, declaring: &[String], class: &str) -> bool {
        declaring
            .iter()
            .any(|other| other != class && self.is_subtype(other, class))
    }

    fn declaring_in_sources(&self) -> HashMap<(String, usize), Vec<String>> {
        let mut found: HashMap<(String, usize), Vec<String>> = HashMap::new();
        for slot in self.classes.own.values() {
            let Slot::Ready(class) = slot else { continue };
            let mut seen = HashSet::new();
            if class.flags & flag::RECORD != 0 {
                for implicit in [("equals", 1), ("hashCode", 0), ("toString", 0)] {
                    seen.insert(implicit);
                    found
                        .entry((implicit.0.to_string(), implicit.1))
                        .or_default()
                        .push(class.name.clone());
                }
            }
            for method in class.methods.iter().filter(|method| !method.is_static) {
                if seen.insert((method.name.as_str(), method.parameters.len())) {
                    found
                        .entry((method.name.clone(), method.parameters.len()))
                        .or_default()
                        .push(class.name.clone());
                }
            }
        }
        found
    }

    /// The names of the fields and methods, in the sources and on the class path, that carry `@GuardedBy`. Empty when
    /// no `GuardedBy` annotation is known; else the class files that mention the annotation are the only ones parsed.
    pub fn guarded_names(&self) -> &HashSet<String> {
        &self.class_scan().guarded
    }

    /// The names that a call, `new`, or method reference to a method or constructor carrying an annotation named
    /// `InlineMe` holds; see `Marked`.
    pub fn inline_me_names(&self) -> &HashSet<String> {
        &self.marked().inline_me
    }

    /// Whether Error Prone's `UnsafeWildcard` can report in any file of the run: a source site or a class file's can
    /// break a bound, or the class path names more entries the index does not read. The class files' part comes from the
    /// class scan, which reads it only when the sources, the manifests and the selected checks leave it open.
    pub fn super_wildcards_may_report(&self) -> bool {
        self.manifest_paths
            || self.source_super_wildcards
            || self.class_wildcard_names().is_none_or(|names| !names.is_empty())
    }

    /// The names through which the `? super` arguments of the class files of the run, the JDK's included, that can
    /// break a bound reach the sources; see `super_wildcards`. `None` when one cannot be placed, or when the class scan
    /// did not read them: `UnsafeWildcard` asks only when they were read.
    fn class_wildcard_names(&self) -> Option<&std::sync::Arc<ClassFileNames>> {
        self.class_scan().wildcards.as_ref()?.as_ref()
    }

    /// The names through which an unsafe `? super` argument of another file or a class file can reach a file: those of
    /// the sources and those of the class files. `None` when the engine cannot tell.
    pub fn unsafe_wildcard_names(&self) -> Option<(&WildcardNames, &ClassFileNames)> {
        if self.manifest_paths {
            return None;
        }
        Some((self.source_wildcard_names.as_ref()?, self.class_wildcard_names()?))
    }

    /// Runs `scan` over the bytes of every class file the index holds that is not a source class, the JDK's and the
    /// class path's, and the versioned entries of multi-release jars, in the groups of the class scan. The tests' read
    /// of the wildcard names on its own, which the class scan must match.
    #[cfg(test)]
    pub(super) fn scan_class_files<T: Send>(&self, scan: impl Fn(&[u8]) -> Vec<T> + Sync) -> Vec<T> {
        let later = self.classes.iter().filter_map(|(_, known)| match known {
            Known::Later(stored) => Some(&stored.origin),
            Known::Ready(_) => None,
        });
        let groups = class_scan::grouped(
            later.chain(self.versioned.iter().map(|stored| &stored.origin)),
            |origin| origin,
        );
        groups
            .par_iter()
            .flat_map_iter(|group| {
                group
                    .iter()
                    .filter_map(|origin| read_bytes(origin))
                    .flat_map(|bytes| scan(&bytes))
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    /// The names of the methods carrying `@RestrictedApi`; see `Marked`.
    pub fn restricted_names(&self) -> &HashSet<String> {
        &self.marked().restricted
    }

    /// See `Marked::immutable_uses`.
    pub fn immutable_uses(&self) -> &HashSet<String> {
        &self.marked().immutable_uses
    }

    /// See `Marked::immutable_interface`.
    pub fn immutable_interface(&self) -> bool {
        self.marked().immutable_interface
    }

    /// Every class of the sources and every class file outside the JDK whose bytes mention a marking annotation.
    fn marked(&self) -> &Marked {
        &self.class_scan().marked
    }

    /// Whether every supertype up to the roots is known, so a negative subtype answer can be trusted.
    pub fn complete(&self, name: &str) -> bool {
        self.lineage(name)
            .iter()
            .all(|ancestor| ancestor.contains('&') || self.classes.contains_key(ancestor))
    }

    /// `complete` for the SpotBugs view: every supertype up to the roots is known and not hidden.
    pub fn complete_seen(&self, name: &str) -> bool {
        self.lineage_seen(name)
            .iter()
            .all(|ancestor| ancestor.contains('&') || self.seen(ancestor))
    }
}

fn canonical_or_literal(entry: &Path) -> PathBuf {
    entry.canonicalize().unwrap_or_else(|_| entry.to_path_buf())
}
