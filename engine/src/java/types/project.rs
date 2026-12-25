//! Builds the type index for one run: JDK and class path first, then every source class in passes.
use super::index::TypeIndex;
use super::model::{ClassInfo, Type};
use super::scope::{FileScope, Resolver, declared_name};
use crate::engine::source::Up;
use crate::engine::source::{SourceFile, walk};
use crate::java::javac::classes;
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use tree_sitter::Node;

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
    /// The settings of the request the project was built for, and a number no other project of the process has.
    pub request: crate::engine::request::Request,
    pub run: u64,
    /// How the code uses the fields some Error Prone fixes change (see `field_uses`).
    pub field_uses: HashMap<(String, String), u8>,
}

fn jdk_home() -> PathBuf {
    PathBuf::from(
        crate::engine::settings::text("--jdk")
            .map(String::from)
            .or_else(|| std::env::var("JAVA_HOME").ok())
            .unwrap_or_default(),
    )
}

/// The major version of the JDK, from its `release` file; zero when it is unknown.
pub fn jdk_major() -> u32 {
    static MAJOR: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *MAJOR.get_or_init(read_jdk_major)
}

fn read_jdk_major() -> u32 {
    let text = std::fs::read_to_string(jdk_home().join("release")).unwrap_or_default();
    let version = text
        .lines()
        .find_map(|line| line.strip_prefix("JAVA_VERSION="))
        .unwrap_or_default()
        .trim_matches('"');
    let first = version.split(['.', '-', '+']).next().unwrap_or_default();
    let major = if first == "1" {
        version.split('.').nth(1).unwrap_or_default()
    } else {
        first
    };
    major.parse().unwrap_or(0)
}

pub(crate) fn jdk_modules() -> Vec<PathBuf> {
    let home = jdk_home();
    let mut modules: Vec<PathBuf> = std::fs::read_dir(home.join("jmods"))
        .map(|entries| entries.filter_map(Result::ok).map(|entry| entry.path()).collect())
        .unwrap_or_default();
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

/// Reads the class files of the source classes and gives their fields the access bits javac wrote: Lombok's
/// `@Value`, `@FieldDefaults` and `@UtilityClass` change them.
fn compiled_members(
    index: &mut TypeIndex,
    sources: &HashMap<String, String>,
    compiled: HashMap<String, super::compiled::CompiledClass>,
    written: HashMap<String, String>,
) -> (HashMap<String, super::compiled::CompiledClass>, HashMap<String, String>) {
    use super::compiled::{ACC_FINAL, ACC_PRIVATE, ACC_PROTECTED, ACC_PUBLIC, ACC_STATIC};
    use super::model::flag;
    let mut binaries = HashMap::new();
    for name in sources.keys() {
        let binary = crate::java::javac::binary(index, name);
        let (Some(class), Some(info)) = (compiled.get(&binary), index.get(name)) else {
            continue;
        };
        let mut info = info.clone();
        for field in &mut info.fields {
            let Some(written) = class.field(&field.name) else {
                continue;
            };
            let bits = [
                (ACC_FINAL, flag::FINAL),
                (ACC_PUBLIC, flag::PUBLIC),
                (ACC_PROTECTED, flag::PROTECTED),
                (ACC_STATIC, flag::STATIC),
            ];
            field.flags &= !(flag::FINAL | flag::PUBLIC | flag::PROTECTED | flag::STATIC);
            field.flags |= bits
                .iter()
                .filter(|(access, _)| written.access & access != 0)
                .map(|(_, bit)| bit)
                .sum::<u32>();
            field.is_private = written.access & ACC_PRIVATE != 0;
        }
        super::compiled_members::add_written(&mut info, class);
        index.put(info);
        binaries.insert(binary, name.clone());
    }
    for (binary, name) in written.into_iter().filter(|(_, name)| !sources.contains_key(name)) {
        binaries.entry(binary).or_insert(name);
    }
    super::compiled_members::add_written_classes(index, &compiled, &mut binaries);
    (compiled, binaries)
}

fn stub(name: String) -> ClassInfo {
    ClassInfo {
        name,
        ..ClassInfo::default()
    }
}

/// The modules of a module path: a folder without `module-info.class` holds modules, as javac reads it, each a jar
/// or a folder of its own.
pub(crate) fn module_entries(path: &[PathBuf]) -> Vec<PathBuf> {
    path.iter()
        .flat_map(|entry| {
            if !entry.is_dir() || entry.join("module-info.class").exists() {
                return vec![entry.clone()];
            }
            let mut held: Vec<PathBuf> = std::fs::read_dir(entry)
                .map(|listed| {
                    listed
                        .flatten()
                        .map(|child| child.path())
                        .filter(|child| child.is_dir() || child.extension().is_some_and(|extension| extension == "jar"))
                        .collect()
                })
                .unwrap_or_default();
            held.sort();
            held
        })
        .collect()
}

pub fn build(files: &[SourceFile], options: &crate::engine::Options) -> JavaProject {
    let java = crate::java::settings::Settings::of(options);
    let (classpath, release) = (&java.classpath, java.release);
    let started = std::time::Instant::now();
    let mut index = TypeIndex::default();
    index.lombok = java.lombok;
    index.lombok_shares_annotations = java.lombok
        && java
            .lombok_version
            .as_deref()
            .is_some_and(super::lombok::shares_annotations);
    index.android_compatible = java.android_compatible;
    index.test_only = options.test_only;
    index.reflective_writes = crate::java::context::role::test_writes(files);
    index.errorprone_checks = crate::java::selection::of(&options.request, "_ErrorProne");
    index.source_level = release.or(java.source).unwrap_or_else(jdk_major);
    let modules = module_entries(&java.module_path);
    let mut entries = [modules.as_slice(), classpath].concat();
    if let Some(view) = &java.spotbugs_classpath {
        // Modules stay visible: the flag names class path entries only.
        index.set_view(&[view.as_slice(), modules.as_slice()].concat());
    }
    index.load_binaries(&entries);
    index.load_modules(&modules);
    // An older release sees the library as it was then: the JDK keeps those signatures in `lib/ct.sym`.
    if !release.is_some_and(|release| index.load_release(&jdk_home().join("lib").join("ct.sym"), release)) {
        let modules = jdk_modules();
        index.load_jdk(&modules);
        entries.extend(modules);
    }
    let binaries_ms = started.elapsed().as_secs_f64() * 1e3;
    let scopes: Vec<FileScope> = files.par_iter().map(FileScope::of).collect();
    let declared: Vec<Vec<(Node, String)>> = files
        .par_iter()
        .zip(&scopes)
        .map(|(file, scope)| {
            let mut found = Vec::new();
            walk(file.tree.root_node(), |node| {
                found.extend(declared_name(file, scope, node).map(|name| (node, name)));
            });
            found
        })
        .collect();
    let mut sources = std::collections::HashMap::new();
    for (file, found) in files.iter().zip(&declared) {
        for (_, name) in found {
            index.put(stub(name.clone()));
            index.source_classes += 1;
            sources.insert(name.clone(), file.path.clone());
        }
    }
    // The member classes Lombok wrote whole go into the index before the source classes resolve their supertypes and
    // members: a written class can extend a builder Lombok wrote (a customized `@SuperBuilder`).
    let compiled = (java.lombok && !java.classes.is_empty()).then(|| super::compiled::read(&java.classes));
    let mut written: HashMap<String, String> = HashMap::new();
    if let Some(compiled) = &compiled {
        for ((_, scope), found) in files.iter().zip(&scopes).zip(&declared) {
            for (_, name) in found {
                let rest = if scope.package.is_empty() {
                    name.as_str()
                } else {
                    name.strip_prefix(&format!("{}.", scope.package)).unwrap_or(name)
                };
                let binary = if scope.package.is_empty() {
                    rest.replace('.', "$")
                } else {
                    format!("{}.{}", scope.package, rest.replace('.', "$"))
                };
                written.insert(binary, name.clone());
            }
        }
        super::compiled_members::add_written_classes(&mut index, compiled, &mut written);
    }
    let each = |index: &TypeIndex, with_members: bool| -> Vec<ClassInfo> {
        files
            .par_iter()
            .zip(&scopes)
            .zip(&declared)
            .flat_map_iter(|((file, scope), declarations)| {
                let resolver = Resolver::new(index, file, scope);
                declarations
                    .iter()
                    .map(|(node, name)| {
                        let mut info = resolver.class_header(*node, name.clone());
                        if with_members {
                            resolver.members(*node, &mut info);
                            resolver.lombok_members(*node, &mut info);
                            resolver.lombok_lock_fields(*node, &mut info);
                            resolver.slf4j_field(*node, &mut info);
                        }
                        info
                    })
                    .collect::<Vec<_>>()
            })
            .collect()
    };
    for with_members in [false, false, true] {
        for info in each(&index, with_members) {
            index.put(info);
        }
    }
    diamond_supertypes(files, &scopes, &declared, &mut index);
    // A constant read from another constant is known once that one is: each round settles one more step.
    for _ in 0..8 {
        let later: Vec<(String, Vec<(String, String)>)> = files
            .par_iter()
            .zip(&scopes)
            .zip(&declared)
            .flat_map_iter(|((file, scope), declarations)| {
                let resolver = Resolver::new(&index, file, scope);
                declarations
                    .iter()
                    .filter_map(|(node, name)| Some((name.clone(), resolver.later_constants(*node, index.get(name)?))))
                    .filter(|(_, found)| !found.is_empty())
                    .collect::<Vec<_>>()
            })
            .collect();
        if later.is_empty() {
            break;
        }
        for (name, found) in later {
            let Some(mut info) = index.get(&name).cloned() else {
                continue;
            };
            for (field, value) in found {
                info.fields
                    .iter_mut()
                    .filter(|known| known.name == field)
                    .for_each(|known| known.constant = Some(value.clone()));
            }
            index.put(info);
        }
    }
    let (compiled, binaries) = match compiled {
        Some(compiled) => compiled_members(&mut index, &sources, compiled, written),
        None => Default::default(),
    };
    for (file, scope) in files.iter().zip(&scopes) {
        let declaration = crate::engine::source::children(file.tree.root_node())
            .into_iter()
            .find(|part| part.kind() == "package_declaration");
        if let Some(declaration) = declaration.filter(|_| file.path.ends_with("package-info.java")) {
            let resolver = Resolver::new(&index, file, scope);
            let flags = resolver.marks(declaration);
            let written = crate::engine::source::children(declaration)
                .into_iter()
                .filter(|part| matches!(part.kind(), "marker_annotation" | "annotation"));
            let names = written
                .filter_map(|annotation| annotation.child_by_field_name("name"))
                .map(|name| file.text_of(name));
            let class_annotations = names
                .map(|name| {
                    resolver
                        .class_name(declaration, name)
                        .unwrap_or_else(|| name.to_string())
                })
                .collect();
            index.put(ClassInfo {
                flags,
                class_annotations,
                package: scope.package.clone(),
                ..stub(format!("{}.package-info", scope.package))
            });
        }
    }
    // A `module-info.java` marks its module the way a `package-info.java` marks its package.
    for (file, scope) in files.iter().zip(&scopes) {
        let module = crate::engine::source::children(file.tree.root_node())
            .into_iter()
            .find(|part| part.kind() == "module_declaration");
        if let Some(module) = module.filter(|_| file.path.ends_with("module-info.java")) {
            index.module_flags |= Resolver::new(&index, file, scope).marks(module);
        }
    }
    let mut packages: Vec<&String> = scopes
        .iter()
        .map(|scope| &scope.package)
        .filter(|package| !package.is_empty())
        .collect();
    packages.sort();
    packages.dedup();
    index.checked_packages = options.request.names("--checkreturnvalue-packages").unwrap_or_else(|| {
        packages
            .iter()
            .filter(|name| !packages.iter().any(|other| name.starts_with(&format!("{other}."))))
            .map(|name| (*name).clone())
            .collect()
    });
    eprintln!(
        "type index: {} binary classes from {} entries in {binaries_ms:.0} ms, {} source classes in {:.0} ms",
        index.binary_classes(),
        entries.len(),
        index.source_classes,
        started.elapsed().as_secs_f64() * 1e3 - binaries_ms
    );
    index.settle();
    index.source_super_wildcards = super::super_wildcards::sources_unsafe(files, &scopes, &index);
    index.source_wildcard_names = super::wildcard_names::collect(files, &scopes, &index);
    let literals = class_literals(files, &scopes, &index);
    let volatiles = fields_where(files, &scopes, |_, field, _| {
        field.kind() == "field_declaration" && crate::java::helpers::has_modifier(field, "volatile")
    });
    let null_finals = fields_where(files, &scopes, |_, field, declarator| {
        let fixed = field.kind() == "constant_declaration" || crate::java::helpers::has_modifier(field, "final");
        fixed
            && declarator
                .child_by_field_name("value")
                .is_some_and(|value| value.kind() == "null_literal")
    });
    let numbers = integer_constants(files);
    let extended = declared
        .iter()
        .flatten()
        .filter_map(|(_, name)| index.get(name)?.superclass.clone())
        .collect();
    let targets = fix_targets(files, &scopes, &index);
    let paths: Vec<&str> = files.iter().map(|file| file.path.as_str()).collect();
    let field_uses = super::field_uses::field_uses(&paths, options.encoding, &index, &targets);
    JavaProject {
        index,
        sources,
        literals,
        serialized: Default::default(),
        encoding: options.encoding,
        volatiles,
        null_finals,
        numbers,
        extended,
        compiled,
        binaries,
        field_uses,
        audit_classes: java.audit_calls.clone(),
        request: options.request.clone(),
        run: crate::engine::request::cache::next_number(),
        changing: Default::default(),
        stores: Default::default(),
        string_fields: Default::default(),
    }
}

/// `new Base<>() { .. }` takes its type arguments from the place it stands in (JLS 15.9.3), so its supertype is
/// `Base<A, B>` and not `Base<K, V>`: every check that matches an override sees `fetch(Key)` implement `fetch(K)`.
/// Inferring them needs the members of every source class, so it runs once those are in the index.
fn diamond_supertypes(
    files: &[SourceFile],
    scopes: &[FileScope],
    declared: &[Vec<(Node, String)>],
    index: &mut TypeIndex,
) {
    let inferred: Vec<(String, Type)> = files
        .par_iter()
        .zip(scopes)
        .zip(declared)
        .flat_map_iter(|((file, scope), declarations)| {
            let resolver = Resolver::new(index, file, scope);
            let anonymous = |node: &Node| node.kind() == "object_creation_expression" && classes::diamond(file, *node);
            declarations
                .iter()
                .filter(|(node, _)| anonymous(node))
                .filter_map(|(node, name)| {
                    let kind = resolver.type_of(*node)?;
                    let given = matches!(&kind, Type::Class(_, given) if !given.is_empty());
                    (given && !kind.open()).then(|| (name.clone(), kind))
                })
                .collect::<Vec<_>>()
        })
        .collect();
    for (name, kind) in inferred {
        let Some(mut info) = index.get(&name).cloned() else {
            continue;
        };
        info.generic_supers = vec![kind];
        index.put(info);
    }
}

/// Puts back, as statements of the blanked body, the class literals, `forName` calls and `assert` statements that
/// `literals` reads.
fn keep_class_objects(file: &SourceFile, body: Node, bytes: &mut [u8]) {
    let mut kept: Vec<(usize, usize, bool)> = Vec::new();
    walk(body, |node| {
        let inside = kept.last().is_some_and(|(_, end, _)| node.start_byte() < *end);
        match node.kind() {
            "assert_statement" if !inside => kept.push((node.start_byte(), node.end_byte(), false)),
            "class_literal" | "method_invocation" if !inside && loads_class(file, node) => {
                kept.push((node.start_byte(), node.end_byte(), true))
            }
            _ => {}
        }
    });
    for (start, end, _) in &kept {
        bytes[*start..*end].copy_from_slice(&file.text.as_bytes()[*start..*end]);
    }
    for (start, end, _) in kept.into_iter().filter(|(_, _, literal)| *literal) {
        let after = bytes[end..body.end_byte()]
            .iter()
            .position(|byte| !matches!(byte, b'\n' | b'\r'))
            .map(|at| end + at);
        match after.filter(|at| bytes[*at] == b' ') {
            Some(at) => bytes[at] = b';',
            None => bytes[start..end]
                .iter_mut()
                .filter(|byte| !matches!(byte, b'\n' | b'\r'))
                .for_each(|byte| *byte = b' '),
        }
    }
}

type FieldTest = fn(&SourceFile, Node, Node) -> bool;

fn mock_annotated(file: &SourceFile, field: Node) -> bool {
    let Some(holder) = crate::java::helpers::modifiers(field) else {
        return false;
    };
    crate::engine::source::children(holder)
        .into_iter()
        .filter(|part| matches!(part.kind(), "marker_annotation" | "annotation"))
        .any(|annotation| {
            annotation
                .child_by_field_name("name")
                .is_some_and(|name| matches!(file.text_of(name), "Mock" | "org.mockito.Mock"))
        })
}

/// Fields whose uses StaticMockMember and MutableGuiceModule ask about: static `@Mock` fields, and the instance fields
/// that are not final in subclasses of Guice's `AbstractModule`.
fn fix_targets(files: &[SourceFile], scopes: &[FileScope], index: &TypeIndex) -> HashSet<(String, String)> {
    let mut targets = fields_where(files, scopes, |file, field, _| {
        crate::java::helpers::has_modifier(field, "static") && mock_annotated(file, field)
    });
    let modules = fields_where(files, scopes, |_, field, _| {
        field.kind() == "field_declaration"
            && !crate::java::helpers::has_modifier(field, "static")
            && !crate::java::helpers::has_modifier(field, "final")
    });
    targets.extend(
        modules
            .into_iter()
            .filter(|(class, _)| index.is_subtype(class, "com.google.inject.AbstractModule")),
    );
    targets
}

fn fields_where(files: &[SourceFile], scopes: &[FileScope], test: FieldTest) -> HashSet<(String, String)> {
    files
        .par_iter()
        .zip(scopes)
        .flat_map_iter(|(file, scope)| {
            let mut found = Vec::new();
            walk(file.tree.root_node(), |node| {
                if !matches!(node.kind(), "field_declaration" | "constant_declaration") {
                    return;
                }
                let Some(class) = super::scope::enclosing_types(scope, node).into_iter().next() else {
                    return;
                };
                let mut cursor = node.walk();
                for declarator in node
                    .children_by_field_name("declarator", &mut cursor)
                    .filter(|declarator| test(file, node, *declarator))
                {
                    found.extend(
                        declarator
                            .child_by_field_name("name")
                            .map(|name| (class.clone(), file.text_of(name).to_string())),
                    );
                }
            });
            found
        })
        .collect()
}

/// The value of an integer or character literal, with an optional minus sign.
pub fn integer_value(file: &SourceFile, node: Node) -> Option<i64> {
    let text = file.text_of(node).replace('_', "");
    match node.kind() {
        "parenthesized_expression" => integer_value(file, node.named_child(0)?),
        "unary_expression" if text.starts_with('-') => {
            integer_value(file, node.child_by_field_name("operand")?).map(|value| -value)
        }
        "decimal_integer_literal" => text.trim_end_matches(['l', 'L']).parse().ok(),
        "hex_integer_literal" => i64::from_str_radix(text.trim_end_matches(['l', 'L']).get(2..)?, 16).ok(),
        "character_literal" => {
            let inner = text.get(1..text.len() - 1)?;
            let mut chars = inner.chars();
            match (chars.next()?, chars.next()) {
                ('\\', Some(escaped)) if inner.len() == 2 => {
                    "btnfr\"'\\".find(escaped).map(|at| [8, 9, 10, 12, 13, 34, 39, 92][at])
                }
                (single, None) => Some(i64::from(u32::from(single))),
                _ => None,
            }
        }
        _ => None,
    }
}

fn integer_constants(files: &[SourceFile]) -> HashMap<String, Option<i64>> {
    let found: Vec<(String, i64)> = files
        .par_iter()
        .flat_map_iter(|file| {
            let mut found = Vec::new();
            walk(file.tree.root_node(), |node| {
                let constant = node.kind() == "constant_declaration"
                    || (node.kind() == "field_declaration"
                        && ["static", "final"]
                            .iter()
                            .all(|word| crate::java::helpers::has_modifier(node, word)));
                if !constant {
                    return;
                }
                let mut cursor = node.walk();
                for declarator in node.children_by_field_name("declarator", &mut cursor) {
                    let value = declarator
                        .child_by_field_name("value")
                        .and_then(|value| integer_value(file, value));
                    if let (Some(name), Some(value)) = (declarator.child_by_field_name("name"), value) {
                        found.push((file.text_of(name).to_string(), value));
                    }
                }
            });
            found
        })
        .collect();
    let mut numbers: HashMap<String, Option<i64>> = HashMap::new();
    for (name, value) in found {
        let entry = numbers.entry(name).or_insert(Some(value));
        if *entry != Some(value) {
            *entry = None;
        }
    }
    numbers
}

fn class_literals(files: &[SourceFile], scopes: &[FileScope], index: &TypeIndex) -> HashSet<String> {
    files
        .par_iter()
        .zip(scopes)
        .flat_map_iter(|(file, scope)| {
            let resolver = Resolver::new(index, file, scope);
            let mut found = Vec::new();
            walk(file.tree.root_node(), |node| match node.kind() {
                "class_literal" => {
                    let named = node.named_child(0).and_then(|written| resolver.type_node(written));
                    found.extend(named.and_then(|kind| match kind {
                        super::model::Type::Class(name, _) => Some(name),
                        _ => None,
                    }));
                }
                "assert_statement" => found.extend(super::scope::enclosing_types(scope, node).pop()),
                "method_invocation" => found.extend(loaded_by_name(&resolver, index, node)),
                _ => {}
            });
            found
        })
        .collect()
}

fn loads_class(file: &SourceFile, node: Node) -> bool {
    let name = node.child_by_field_name("name").map(|name| file.text_of(name));
    node.kind() == "class_literal" || (name == Some("forName") && node.child_by_field_name("object").is_some())
}

/// The class `Class.forName` loads when its one argument is a constant: javac writes the name into the class file.
fn loaded_by_name(resolver: &Resolver, index: &TypeIndex, call: Node) -> Option<String> {
    let arguments = call.child_by_field_name("arguments")?;
    if resolver.file.text_of(call.child_by_field_name("name")?) != "forName" || arguments.named_child_count() != 1 {
        return None;
    }
    let on_class = matches!(resolver.receiver(call.child_by_field_name("object")?)?, super::expr::Receiver::Static(owner) if owner == "java.lang.Class");
    let binary = resolver
        .constant_string(arguments.named_child(0)?)
        .filter(|_| on_class)?;
    let dotted = binary.replace('$', ".");
    Some(if index.get(&dotted).is_some() { dotted } else { binary })
}

const CLASS_BODIES: [&str; 4] = ["class_body", "interface_body", "enum_body", "annotation_type_body"];

/// Whether the node is a `? super` wildcard, which `UnsafeWildcard`'s gate reads wherever it is written.
fn super_wildcard(node: Node) -> bool {
    node.kind() == "wildcard"
        && crate::engine::source::children(node)
            .iter()
            .any(|part| part.kind() == "super")
}

/// The file with the bodies of methods, constructors and initializers blanked, unless a class is declared inside, a
/// `? super` wildcard is written inside, or a unicode escape is (it can spell `super`).
/// Every byte keeps its place, so what is left sits at the same line and column.
pub fn outline(file: &SourceFile) -> String {
    let mut bytes = file.text.as_bytes().to_vec();
    let mut pending = vec![file.tree.root_node()];
    while let Some(node) = pending.pop() {
        let body = matches!(node.kind(), "block" | "constructor_body")
            && node.up().is_some_and(|parent| {
                matches!(
                    parent.kind(),
                    "method_declaration"
                        | "constructor_declaration"
                        | "compact_constructor_declaration"
                        | "static_initializer"
                        | "class_body"
                )
            });
        if body && node.end_byte() - node.start_byte() >= 2 {
            let mut keep = file.text[node.start_byte()..node.end_byte()].contains("\\u");
            walk(node, |inner| {
                keep |= CLASS_BODIES.contains(&inner.kind()) || super_wildcard(inner)
            });
            if !keep {
                for byte in &mut bytes[node.start_byte() + 1..node.end_byte() - 1] {
                    if *byte != b'\n' && *byte != b'\r' {
                        *byte = b' ';
                    }
                }
                keep_class_objects(file, node, &mut bytes);
            }
            continue;
        }
        let mut cursor = node.walk();
        pending.extend(node.children(&mut cursor));
    }
    String::from_utf8(bytes).expect("blanking keeps the text valid")
}
