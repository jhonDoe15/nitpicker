//! The classes the source files of a run declare, and the passes that describe them in the index.
use crate::engine::source::{SourceFile, children, walk};
use crate::java::javac::classes;
use crate::java::types::index::TypeIndex;
use crate::java::types::model::{ClassInfo, Type};
use crate::java::types::scope::{FileScope, Resolver, declared_name};
use rayon::prelude::*;
use std::collections::HashMap;
use tree_sitter::Node;

/// How many constants may each read the next one.
const ROUNDS: usize = 8;

pub struct Declared<'f> {
    pub files: &'f [SourceFile],
    pub scopes: Vec<FileScope>,
    /// The classes of each file with their names.
    classes: Vec<Vec<(Node<'f>, String)>>,
}

impl<'f> Declared<'f> {
    pub fn of(files: &'f [SourceFile]) -> Self {
        let scopes: Vec<FileScope> = files.par_iter().map(FileScope::of).collect();
        let classes = files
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
        Self { files, scopes, classes }
    }

    pub fn names(&self) -> impl Iterator<Item = &String> {
        self.classes.iter().flatten().map(|(_, name)| name)
    }

    /// Puts each class into the index by name only, and tells the file that declares it.
    pub fn announce(&self, index: &mut TypeIndex) -> HashMap<String, String> {
        let mut sources = HashMap::new();
        for (file, found) in self.files.iter().zip(&self.classes) {
            for (_, name) in found {
                index.put(stub(name.clone()));
                index.source_classes += 1;
                sources.insert(name.clone(), file.path.clone());
            }
        }
        sources
    }

    /// The name of each class by its binary name.
    pub fn binary_names(&self) -> HashMap<String, String> {
        let mut names = HashMap::new();
        for (scope, found) in self.scopes.iter().zip(&self.classes) {
            let prefix = if scope.package.is_empty() {
                String::new()
            } else {
                format!("{}.", scope.package)
            };
            for (_, name) in found {
                let rest = name.strip_prefix(&prefix).unwrap_or(name);
                names.insert(format!("{prefix}{}", rest.replace('.', "$")), name.clone());
            }
        }
        names
    }

    /// What `read` gives for each class, in the order of the files.
    fn each<T: Send>(
        &self,
        index: &TypeIndex,
        read: impl Fn(&Resolver, Node<'f>, &String) -> Option<T> + Sync,
    ) -> Vec<T> {
        self.files
            .par_iter()
            .zip(&self.scopes)
            .zip(&self.classes)
            .flat_map_iter(|((file, scope), found)| {
                let resolver = Resolver::new(index, file, scope);
                let read = found.iter().filter_map(|(node, name)| read(&resolver, *node, name));
                read.collect::<Vec<_>>()
            })
            .collect()
    }

    /// Describes every class: its supertypes first, which take two passes to see each other, then its members.
    pub fn describe(&self, index: &mut TypeIndex) {
        for with_members in [false, false, true] {
            let infos = self.each(index, |resolver, node, name| {
                let mut info = resolver.class_header(node, name.clone());
                if with_members {
                    resolver.members(node, &mut info);
                    resolver.lombok_members(node, &mut info);
                    resolver.lombok_lock_fields(node, &mut info);
                    resolver.slf4j_field(node, &mut info);
                }
                Some(info)
            });
            for info in infos {
                index.put(info);
            }
        }
        self.infer_diamonds(index);
        self.settle_constants(index);
    }

    /// `new Base<>() { .. }` takes its type arguments from the place it stands in (JLS 15.9.3), so its supertype is
    /// `Base<A, B>` and not `Base<K, V>`: every check that matches an override sees `fetch(Key)` implement `fetch(K)`.
    /// Inferring them needs the members of every source class, so it runs once those are in the index.
    fn infer_diamonds(&self, index: &mut TypeIndex) {
        let inferred = self.each(index, |resolver, node, name| {
            if node.kind() != "object_creation_expression" || !classes::diamond(resolver.file, node) {
                return None;
            }
            let kind = resolver.type_of(node)?;
            let given = matches!(&kind, Type::Class(_, given) if !given.is_empty());
            (given && !kind.open()).then(|| (name.clone(), kind))
        });
        for (name, kind) in inferred {
            change(index, &name, |info| info.generic_supers = vec![kind]);
        }
    }

    /// A constant read from another constant is known once that one is: each round settles one more step.
    fn settle_constants(&self, index: &mut TypeIndex) {
        for _ in 0..ROUNDS {
            let later = self.each(index, |resolver, node, name| {
                let found = resolver.later_constants(node, index.get(name)?);
                (!found.is_empty()).then(|| (name.clone(), found))
            });
            if later.is_empty() {
                break;
            }
            for (name, found) in later {
                change(index, &name, |info| set_constants(info, found));
            }
        }
    }

    /// A `package-info.java` marks its package, and a `module-info.java` its module.
    pub fn mark_packages(&self, index: &mut TypeIndex) {
        for (file, scope) in self.files.iter().zip(&self.scopes) {
            if file.path.ends_with("package-info.java")
                && let Some(package) = part(file, "package_declaration")
            {
                let info = package_info(&Resolver::new(index, file, scope), package);
                index.put(info);
            }
        }
        for (file, scope) in self.files.iter().zip(&self.scopes) {
            if file.path.ends_with("module-info.java")
                && let Some(module) = part(file, "module_declaration")
            {
                let marks = Resolver::new(index, file, scope).marks(module);
                index.module_flags |= marks;
            }
        }
    }

    /// The packages of the sources that are not inside another one.
    pub fn top_packages(&self) -> Vec<String> {
        let packages = self.scopes.iter().map(|scope| &scope.package);
        let mut packages: Vec<&String> = packages.filter(|package| !package.is_empty()).collect();
        packages.sort();
        packages.dedup();
        let is_top = |name: &&&String| !packages.iter().any(|other| name.starts_with(&format!("{other}.")));
        packages.iter().filter(is_top).map(|name| (*name).clone()).collect()
    }
}

fn stub(name: String) -> ClassInfo {
    ClassInfo {
        name,
        ..ClassInfo::default()
    }
}

fn change(index: &mut TypeIndex, name: &str, change: impl FnOnce(&mut ClassInfo)) {
    if let Some(mut info) = index.get(name).cloned() {
        change(&mut info);
        index.put(info);
    }
}

fn set_constants(info: &mut ClassInfo, found: Vec<(String, String)>) {
    for (name, value) in found {
        for field in info.fields.iter_mut().filter(|field| field.name == name) {
            field.constant = Some(value.clone());
        }
    }
}

fn part<'t>(file: &'t SourceFile, kind: &str) -> Option<Node<'t>> {
    let parts = children(file.tree.root_node());
    parts.into_iter().find(|part| part.kind() == kind)
}

/// The class a `package-info.java` compiles to, with the annotations of the package.
fn package_info(resolver: &Resolver, declaration: Node) -> ClassInfo {
    let package = &resolver.scope.package;
    let annotation = |part: &Node| matches!(part.kind(), "marker_annotation" | "annotation");
    let written = children(declaration).into_iter().filter(annotation);
    let names = written.filter_map(|annotation| annotation.child_by_field_name("name"));
    ClassInfo {
        flags: resolver.marks(declaration),
        class_annotations: names
            .map(|name| {
                let name = resolver.file.text_of(name);
                let known = resolver.class_name(declaration, name);
                known.unwrap_or_else(|| name.to_string())
            })
            .collect(),
        package: package.clone(),
        ..stub(format!("{package}.package-info"))
    }
}
