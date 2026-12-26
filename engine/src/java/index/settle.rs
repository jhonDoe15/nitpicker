use super::query::{Answer, View};
use super::summary::{Kind, Member, Role, Symbol, Type};
use crate::engine::nodes::sitter::below_root;
use crate::engine::source::{SourceFile, walk};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::path::Path;
use tree_sitter::Node;

const STATIC: u32 = 0x0008;
const FINAL: u32 = 0x0010;
const INTERFACE: u32 = 0x0200;
const ABSTRACT: u32 = 0x0400;
const THREAD_LOCALS: [&str; 2] = [":Ljava/lang/ThreadLocal;", ":Ljava/lang/InheritableThreadLocal;"];
const HARMLESS: &str = "java/lang/Deprecated";

pub fn bounded_thread_locals(view: &View) -> Vec<Value> {
    let reflected = reflected(view);
    let mut found = Vec::new();
    for module in view.index.modules.values() {
        for owner in module.types.iter().filter(|owner| owner.role != Role::Test) {
            let fields: Vec<&str> = owner
                .members
                .iter()
                .filter_map(|member| thread_local(view, member))
                .collect();
            let Some(source) = owner.source.as_deref().filter(|_| !fields.is_empty()) else {
                continue;
            };
            if !made_only_at_startup(view, &reflected, owner.name) {
                continue;
            }
            for line in lines(source, view.index.names.text(owner.name), &fields) {
                found.push(json!({ "source": source, "line": line }));
            }
        }
    }
    found.sort_by_cached_key(Value::to_string);
    found
}

fn reflected(view: &View) -> HashSet<Symbol> {
    let mut found = HashSet::new();
    for module in view.index.modules.values() {
        let tests = module.types.iter().filter(|found| found.role == Role::Test);
        let tests: HashSet<&str> = tests.map(|found| view.index.names.text(found.name)).collect();
        let taken = module
            .references
            .iter()
            .filter(|reference| matches!(reference.kind, Kind::Literal | Kind::Lambda));
        for reference in taken {
            let from = view.index.names.text(reference.from);
            if !tests.contains(from.split('#').next().unwrap_or(from)) {
                found.insert(reference.target);
            }
        }
    }
    found
}

fn thread_local<'a>(view: &View<'a>, member: &Member) -> Option<&'a str> {
    if member.access & (STATIC | FINAL) != FINAL {
        return None;
    }
    let (_, field) = view.index.names.text(member.name).split_once('#')?;
    THREAD_LOCALS.iter().find_map(|kind| field.strip_suffix(kind))
}

fn made_only_at_startup(view: &View, reflected: &HashSet<Symbol>, owner: Symbol) -> bool {
    let Answer::Known(mut family) = view.subtypes(owner) else {
        return false;
    };
    family.push(owner);
    let mut created_in_initializer = false;
    for name in &family {
        let Some(found) = view.type_of(*name) else { return false };
        if found.role == Role::Test {
            continue;
        }
        if reflected.contains(name) || !closed(view, found) {
            return false;
        }
        if found.access & (ABSTRACT | INTERFACE) != 0 {
            continue;
        }
        let Some(at_startup) = creations(view, found, &family) else {
            return false;
        };
        created_in_initializer |= at_startup;
    }
    created_in_initializer
}

fn harmless(view: &View, annotations: &[Symbol]) -> bool {
    annotations
        .iter()
        .all(|annotation| view.index.names.text(*annotation) == HARMLESS)
}

fn closed(view: &View, found: &Type) -> bool {
    matches!(view.users(found.name), Answer::Known(_))
        && view.published(found.name) == Answer::Known(false)
        && !view.extends_outside(found.name)
        && !view.named(found.name)
        && harmless(view, &found.annotations)
}

fn creations(view: &View, found: &Type, family: &[Symbol]) -> Option<bool> {
    let constructors = found
        .members
        .iter()
        .filter(|member| view.index.names.text(member.name).contains("#<init>("));
    let (mut used, mut at_startup) = (false, false);
    for constructor in constructors {
        let Answer::Known(users) = view.users(constructor.name) else {
            return None;
        };
        if !harmless(view, &constructor.annotations) {
            return None;
        }
        for user in users.iter().filter(|user| user.role != Role::Test) {
            let (class, method) = view.index.names.text(user.from).split_once('#')?;
            let class = view.index.names.find(class)?;
            let initializer = method.starts_with("<clinit>");
            let chained = method.starts_with("<init>") && family.contains(&class);
            if user.kind != Kind::Call || !(initializer || chained) || has_initializer_lambda(view, class) {
                return None;
            }
            used = true;
            at_startup |= initializer;
        }
    }
    used.then_some(at_startup)
}

fn has_initializer_lambda(view: &View, class: Symbol) -> bool {
    view.type_of(class).is_none_or(|found| {
        found.members.iter().any(|member| {
            let name = view.index.names.text(member.name);
            name.contains("#lambda$static$") || name.contains("#lambda$new$")
        })
    })
}

fn lines(source: &Path, owner: &str, fields: &[&str]) -> Vec<usize> {
    let Some(file) = crate::engine::runner::parse(&source.to_path_buf(), &crate::java::Java) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    walk(below_root(file.tree.root_node(), "program"), |node| {
        if node.kind() == "field_declaration" && binary_name(&file, node) == owner {
            found.extend(values(&file, node, fields).into_iter().map(|value| file.line(value)));
        }
    });
    found
}

fn values<'t>(file: &SourceFile, field: Node<'t>, fields: &[&str]) -> Vec<Node<'t>> {
    let mut cursor = field.walk();
    field
        .children_by_field_name("declarator", &mut cursor)
        .filter(|declarator| {
            declarator
                .child_by_field_name("name")
                .is_some_and(|name| fields.contains(&file.text_of(name)))
        })
        .filter_map(|declarator| declarator.child_by_field_name("value"))
        .collect()
}

pub(super) fn binary_name(file: &SourceFile, node: Node) -> String {
    let mut types = Vec::new();
    let mut at = node.parent();
    while let Some(above) = at {
        match above.kind() {
            "class_declaration"
            | "enum_declaration"
            | "record_declaration"
            | "interface_declaration"
            | "annotation_type_declaration" => {
                types.extend(above.child_by_field_name("name").map(|name| file.text_of(name)));
            }
            "object_creation_expression" | "method_declaration" | "constructor_declaration" => return String::new(),
            _ => {}
        }
        at = above.parent();
    }
    types.reverse();
    let mut cursor = file.tree.root_node().walk();
    let package = file
        .tree
        .root_node()
        .children(&mut cursor)
        .find(|child| child.kind() == "package_declaration")
        .and_then(|declaration| declaration.named_child(u32::try_from(declaration.named_child_count() - 1).ok()?));
    let nested = types.join("$");
    package.map_or_else(
        || nested.clone(),
        |name| format!("{}/{nested}", file.text_of(name).replace('.', "/")),
    )
}
