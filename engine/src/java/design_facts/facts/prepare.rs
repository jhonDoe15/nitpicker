//! The getters, accessors, design kinds and method ids, Lombok's included.
use crate::java::design_facts::ast::{Ast, Flavor, Id, Kind, PROTECTED, PUBLIC, text};
use crate::java::design_facts::model::{Method, TypeInfo};
use crate::java::design_facts::resolve::Project;
use std::collections::{HashMap, HashSet};
use std::path::Path;

const REPLACING: &[&str] = &["Setter", "AllArgsConstructor", "Builder", "With", "Data"];

/// The last segment of an annotation's type.
pub(crate) fn annotation_name(ast: &Ast, annotation: Id) -> String {
    let Kind::Annotation(name, _) = ast.kind(annotation) else {
        return String::new();
    };
    text::segments(ast, *name)
        .and_then(|mut names| names.pop())
        .unwrap_or_default()
}

fn annotated(ast: &Ast, annotations: &[Id], name: &str) -> bool {
    annotations
        .iter()
        .any(|annotation| annotation_name(ast, *annotation) == name)
}

/// The first annotation of that name, without blanks.
fn annotation_text(ast: &Ast, annotations: &[Id], name: &str) -> String {
    let found = annotations
        .iter()
        .find(|annotation| annotation_name(ast, **annotation) == name);
    found.map_or_default(|annotation| text::source_text(ast, *annotation))
}

pub(crate) fn prepare(project: &mut Project, root: &Path) {
    let mut disabled = HashMap::new();
    for index in 0..project.types.len() {
        let folder = root
            .join(&project.units[project.types[index].unit].file)
            .parent()
            .map(Path::to_path_buf);
        let folder = folder.unwrap_or_else(|| root.to_path_buf());
        let off = *disabled
            .entry(folder.clone())
            .or_insert_with(|| renames_accessors(&folder, root));
        apply_lombok(project, index);
        if !off {
            add_getters(project, index);
        }
    }
    for index in 0..project.types.len() {
        mark_accessors(project, index);
        add_record_accessors(project, index);
    }
    for index in 0..project.types.len() {
        project.types[index].design_kind = design_kind(project, index);
        assign_ids(project, index);
    }
}

/// Whether a `lombok.config` from the folder up to the project root changes the accessor names.
fn renames_accessors(folder: &Path, root: &Path) -> bool {
    let mut current = Some(folder);
    while let Some(folder) = current.filter(|folder| folder.starts_with(root)) {
        let config = folder.join("lombok.config");
        if config.is_file() {
            let changed = std::fs::read(config).map_or(true, |bytes| {
                let text = String::from_utf8_lossy(&bytes);
                text.contains("lombok.accessors") || text.contains("lombok.getter")
            });
            if changed {
                return true;
            }
        }
        current = folder.parent();
    }
    false
}

fn apply_lombok(project: &mut Project, index: usize) {
    let info = &project.types[index];
    if !project.units[info.unit].lombok {
        return;
    }
    let annotations = &project.ast.class(info.tree).mods.annotations;
    let value = annotated(&project.ast, annotations, "Value");
    let data = annotated(&project.ast, annotations, "Data");
    let defaults = annotation_text(&project.ast, annotations, "FieldDefaults");
    let replaceable = !value && REPLACING.iter().any(|name| annotated(&project.ast, annotations, name));
    let lombok = &mut project.types[index].lombok;
    lombok.data = value || data;
    lombok.private_fields = value || defaults.contains("PRIVATE");
    lombok.final_fields = value || defaults.contains("makeFinal=true");
    lombok.replaceable = replaceable;
}

fn getter_name(field: &str, boolean: bool) -> String {
    let capitalized = || {
        let mut chars = field.chars();
        chars.next().map_or_default(|first| {
            let mut upper = first.to_uppercase();
            let single = if upper.len() == 1 { upper.next() } else { None };
            std::iter::once(single.unwrap_or(first))
                .chain(chars)
                .collect::<String>()
        })
    };
    if !boolean {
        return format!("get{}", capitalized());
    }
    let prefixed = field.len() > 2
        && field
            .strip_prefix("is")
            .is_some_and(|rest| rest.starts_with(char::is_uppercase));
    if prefixed {
        field.to_string()
    } else {
        format!("is{}", capitalized())
    }
}

fn accessor(name: String, returns: Option<Id>, field: &str, flags: u8, line: usize) -> Method {
    Method {
        tree: None,
        name,
        params: Vec::new(),
        returns,
        flags,
        line,
        type_vars: HashSet::new(),
        id: String::new(),
        accessor_field: Some(field.to_string()),
    }
}

fn declares_getter(info: &TypeInfo, name: &str) -> bool {
    info.methods
        .iter()
        .any(|method| method.name == name && method.params.is_empty())
}

fn add_getters(project: &mut Project, index: usize) {
    let ast = &project.ast;
    let info = &project.types[index];
    let class = &ast.class(info.tree).mods.annotations;
    if !project.units[info.unit].lombok || annotated(ast, class, "Accessors") {
        return;
    }
    let whole = info.lombok.data || annotated(ast, class, "Getter");
    let mut added: Vec<Method> = Vec::new();
    for field in &info.fields {
        let variable = ast.variable(field.node);
        let own = &variable.mods.annotations;
        let marked = annotated(ast, own, "Getter");
        if !(marked || whole) || field.is_static || annotated(ast, own, "Accessors") {
            continue;
        }
        let level = annotation_text(ast, if marked { own } else { class }, "Getter");
        if ["NONE", "PRIVATE", "PACKAGE"].iter().any(|word| level.contains(word)) {
            continue;
        }
        let flags = if level.contains("PROTECTED") { PROTECTED } else { PUBLIC };
        let boolean = variable.ty.is_some_and(|ty| text::source_text(ast, ty) == "boolean");
        let name = getter_name(&field.name, boolean);
        if !declares_getter(info, &name) && !added.iter().any(|method| method.name == name) {
            added.push(accessor(name, variable.ty, &field.name, flags, ast.at(field.node).line));
        }
    }
    project.types[index].methods.extend(added);
}

fn mark_accessors(project: &mut Project, index: usize) {
    let ast = &project.ast;
    let info = &mut project.types[index];
    let mut found = Vec::new();
    for (at, method) in info.methods.iter().enumerate() {
        if method.is_constructor() || method.is_static() || !method.params.is_empty() {
            continue;
        }
        let Some(returned) = text::returned_name(ast, method.body(ast)) else {
            continue;
        };
        if info.field(&returned).is_some_and(|field| !info.fields[field].is_static) {
            found.push((at, returned));
        }
    }
    for (at, field) in found {
        info.methods[at].accessor_field = Some(field);
    }
}

fn add_record_accessors(project: &mut Project, index: usize) {
    let ast = &project.ast;
    let info = &mut project.types[index];
    if info.flavor != Flavor::Record {
        return;
    }
    let mut added = Vec::new();
    for field in &info.fields {
        if !field.is_static && !declares_getter(info, &field.name) {
            let (name, line) = (field.name.clone(), ast.at(field.node).line);
            added.push(accessor(name, ast.variable(field.node).ty, &field.name, PUBLIC, line));
        }
    }
    info.methods.extend(added);
}

fn design_kind(project: &Project, index: usize) -> &'static str {
    let info = &project.types[index];
    match info.flavor {
        Flavor::Interface | Flavor::Annotation => "interface",
        Flavor::Enum => "enum",
        Flavor::Record => "data",
        Flavor::Class => {
            let behaves = info
                .methods
                .iter()
                .any(|method| !method.is_constructor() && !trivial(&project.ast, method));
            if behaves { "class" } else { "data" }
        }
    }
}

fn trivial(ast: &Ast, method: &Method) -> bool {
    method.accessor_field.is_some()
        || (!method.is_static()
            && ((method.params.is_empty() && matches!(method.name.as_str(), "toString" | "hashCode"))
                || method.is_equals()
                || is_setter(ast, method)))
}

/// `setX(v)` whose body is one plain assignment.
fn is_setter(ast: &Ast, method: &Method) -> bool {
    if !method.name.starts_with("set") || method.params.len() != 1 {
        return false;
    }
    let Some(Kind::Block(statements)) = method.body(ast).map(|body| ast.kind(body)) else {
        return false;
    };
    let [only] = statements[..] else { return false };
    matches!(ast.kind(only), Kind::Statement(expression) if matches!(ast.kind(*expression), Kind::Assign(..)))
}

fn assign_ids(project: &mut Project, index: usize) {
    let info = &project.types[index];
    let mut names: HashMap<&str, usize> = HashMap::new();
    for method in &info.methods {
        *names.entry(&method.name).or_default() += 1;
    }
    let id = |method: &Method, written: bool| {
        let suffix = if names[method.name.as_str()] > 1 {
            let params = method.params.iter().map(|param| {
                param.ty.map_or_default(|ty| {
                    if written {
                        text::written_text(&project.ast, ty).replace("this.", "")
                    } else {
                        text::type_text(&project.ast, ty)
                    }
                })
            });
            format!("({})", params.collect::<Vec<_>>().join(","))
        } else {
            String::new()
        };
        format!("{}.{}{suffix}", info.id, method.name)
    };
    let short: Vec<String> = info.methods.iter().map(|method| id(method, false)).collect();
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for one in &short {
        *counts.entry(one).or_default() += 1;
    }
    let mut seen: HashMap<String, usize> = HashMap::new();
    let chosen: Vec<String> = info
        .methods
        .iter()
        .zip(&short)
        .map(|(method, short)| {
            let written = if counts[short.as_str()] > 1 {
                id(method, true)
            } else {
                short.clone()
            };
            let ordinal = seen.entry(written.clone()).or_default();
            *ordinal += 1;
            if *ordinal == 1 {
                written
            } else {
                format!("{written}~{ordinal}")
            }
        })
        .collect();
    for (method, id) in project.types[index].methods.iter_mut().zip(chosen) {
        method.id = id;
    }
}
