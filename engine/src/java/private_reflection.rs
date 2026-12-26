//! `ReflectionOnPrivateMemberInTest`: a test that reads a private field or calls a private method of a project class
//! through Spring's `ReflectionTestUtils` pins the implementation behind the class's interface. Library targets,
//! members named by anything but a constant and `setField` are left alone.
use super::fields::Fields;
use super::helpers::{report, under_any};
use super::serial_fixtures::is_test_source;
use super::types::expr::unwrap;
use super::types::index::TypeIndex;
use super::types::model::Type;
use super::types::project::JavaProject;
use super::types::scope::{FileScope, Resolver};
use crate::engine::source::{SourceFile, walk};
use crate::engine::{FileRule, Project, finding::Finding};
use std::collections::HashSet;
use tree_sitter::Node;

pub const ID: &str = "ReflectionOnPrivateMemberInTest";

const UTILITY: &str = "org.springframework.test.util.ReflectionTestUtils";
const STATIC_IMPORT: &str = "import static org.springframework.test.util.ReflectionTestUtils.";

pub struct ReflectionOnPrivateMemberInTest;

#[derive(Clone, Copy)]
enum Access {
    Read,
    Call,
}

impl FileRule for ReflectionOnPrivateMemberInTest {
    fn id(&self) -> &'static str {
        ID
    }
    fn needs_project(&self) -> bool {
        true
    }
    fn check(&self, _file: &SourceFile, _out: &mut Vec<Finding>) {}
    fn check_in(&self, file: &SourceFile, project: &Project, out: &mut Vec<Finding>) {
        let Some(project) = project.downcast_ref::<JavaProject>() else {
            return;
        };
        let roots = project.request.paths("--main-roots");
        let test = if roots.is_empty() {
            is_test_source(&file.path)
        } else {
            !under_any(&file.path, &roots)
        };
        if !test || !file.text.contains("ReflectionTestUtils") {
            return;
        }
        let scope = FileScope::of(file);
        let resolver = Resolver::new(&project.index, file, &scope);
        walk(file.tree.root_node(), |node| check_call(&resolver, node, out));
    }
}

fn access(resolver: &Resolver, call: Node) -> Option<Access> {
    let access = match resolver.file.text_of(call.field("name")?) {
        "getField" => Access::Read,
        "invokeMethod" => Access::Call,
        _ => return None,
    };
    let of_utility = match call.field("object") {
        Some(object) => resolver
            .class_name(call, resolver.file.text_of(object))
            .is_some_and(|name| name == UTILITY),
        None => imported_alone(resolver.file, resolver.file.text_of(call.field("name")?)),
    };
    of_utility.then_some(access)
}

/// Whether an unqualified call of the name can only be the utility's: it is imported, and the file declares no
/// method of that name.
fn imported_alone(file: &SourceFile, name: &str) -> bool {
    let imported = [name, "*"]
        .iter()
        .any(|member| file.text.contains(&format!("{STATIC_IMPORT}{member};")));
    let mut declared = false;
    walk(file.tree.root_node(), |node| {
        declared |=
            node.kind() == "method_declaration" && node.field("name").is_some_and(|own| file.text_of(own) == name);
    });
    imported && !declared
}

fn class_named(resolver: &Resolver, expression: Node) -> Option<String> {
    match resolver.type_of(expression)? {
        Type::Class(name, arguments) if name == "java.lang.Class" => arguments.first().map(|of| of.name().clone()),
        _ => None,
    }
}

/// The class and the constant member name, at the positions the utility's overloads give them: `(target, name)` or
/// `(target, class, name)`.
fn named_member<'t>(resolver: &Resolver, arguments: &[Node<'t>]) -> Option<(String, Node<'t>, String)> {
    let (target, second) = (*arguments.first()?, *arguments.get(1)?);
    let (class, at) = match class_named(resolver, second) {
        Some(class) => (class, *arguments.get(2)?),
        None => (target_class(resolver, target)?, second),
    };
    Some((class, at, resolver.constant_string(at)?))
}

/// Whether the file declares the class, as a test does its own fixtures.
fn declared_here(file: &SourceFile, simple: &str) -> bool {
    let mut declared = false;
    walk(file.tree.root_node(), |node| {
        let kind = matches!(
            node.kind(),
            "class_declaration" | "record_declaration" | "enum_declaration"
        );
        declared |= kind && node.field("name").is_some_and(|name| file.text_of(name) == simple);
    });
    declared
}

fn target_class(resolver: &Resolver, target: Node) -> Option<String> {
    match resolver.type_of(target)? {
        Type::Class(name, arguments) if name == "java.lang.Class" => arguments.first().map(|of| of.name().clone()),
        Type::Class(name, _) => Some(name),
        _ => None,
    }
}

/// Whether every member of the name, in the nearest source class that declares one, is private.
fn is_private(index: &TypeIndex, class: &str, member: &str, access: Access) -> bool {
    let mut current = Some(class.to_string());
    let mut seen = HashSet::new();
    while let Some(name) = current.filter(|name| index.from_source(name) && seen.insert(name.clone())) {
        let Some(info) = index.get(&name) else { return false };
        let private: Vec<bool> = match access {
            Access::Read => info
                .fields
                .iter()
                .filter(|field| field.name == member)
                .map(|field| field.is_private)
                .collect(),
            Access::Call => info
                .methods
                .iter()
                .filter(|method| method.name == member)
                .map(|method| method.is_private)
                .collect(),
        };
        if !private.is_empty() {
            return private.iter().all(|&private| private);
        }
        current = info.superclass.clone();
    }
    false
}

fn check_call(resolver: &Resolver, node: Node, out: &mut Vec<Finding>) {
    if node.kind() != "method_invocation" {
        return;
    }
    let Some(access) = access(resolver, node) else { return };
    let Some(list) = node.field("arguments") else { return };
    let mut cursor = list.walk();
    let arguments: Vec<Node> = list
        .named_children(&mut cursor)
        .filter(|child| !child.kind().ends_with("comment"))
        .map(unwrap)
        .collect();
    let Some((class, at, member)) = named_member(resolver, &arguments) else {
        return;
    };
    let simple = class.rsplit('.').next().unwrap_or(&class);
    if !declared_here(resolver.file, simple) && is_private(resolver.index, &class, &member, access) {
        let message = format!(
            "This test reaches the private `{member}` of {simple} by reflection, so {simple} cannot change behind its \
             interface. \
             Test it through a method callers use, or move the hidden logic into a class of its own with its own \
             interface."
        );
        report(out, resolver.file, at, ID, message);
    }
}
