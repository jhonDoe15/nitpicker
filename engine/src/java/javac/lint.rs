//! `_JavacLint` reports what `javac -Xlint` reports, from the type index instead of a compile. Only `rawtypes`
//! so far: a generic class named without type arguments, at the line of its name, as `found raw type: List`.
//! `@SuppressWarnings` is not honored, as in the lint compile, which blanks it. The cases and the warnings
//! `javac` 21 gives for them are in `tests/fixtures/javac-lint`, `tests/expected/javac-lint.json`.
use crate::engine::source::{SourceFile, parent};
use crate::engine::{FileRule, Project, finding::Finding};
use crate::java::types::index::TypeIndex;
use crate::java::types::model::{ClassInfo, flag};
use crate::java::types::project::JavaProject;
use crate::java::types::scope::{FileScope, Resolver};
use tree_sitter::Node;

pub struct JavacLint;

impl FileRule for JavacLint {
    fn id(&self) -> &'static str {
        "_JavacLint"
    }
    fn needs_project(&self) -> bool {
        true
    }
    fn check(&self, _file: &SourceFile, _out: &mut Vec<Finding>) {}
    fn check_in(&self, file: &SourceFile, project: &Project, out: &mut Vec<Finding>) {
        let Some(project) = project.downcast_ref::<JavaProject>() else { return };
        let scope = &FileScope::of(file);
        let resolver = &Resolver::new(&project.index, file, scope);
        let _parents = crate::engine::source::ParentTable::of(file.tree.root_node());
        crate::engine::source::walk(file.tree.root_node(), |node| {
            if !matches!(node.kind(), "type_identifier" | "scoped_type_identifier") || !whole_type(node) {
                return;
            }
            let Some(name) = raw_name(&project.index, resolver, file, node) else { return };
            let line = last_segment(node).start_position().row + 1;
            // javac reports the components of a record twice: once for the field and once for the accessor.
            let times = if is_record_component(node) { 2 } else { 1 };
            for _ in 0..times {
                out.push(Finding { file: file.path.clone(), line, column: 0, rule: "rawtypes".into(), message: format!("found raw type: {name}"), symbol: None, priority: None, arguments: None, end: None });
            }
        });
    }
}

/// Whether the node is a type in its own right: not the name inside `List<String>`, not a part of a
/// qualified name, not the name of a type parameter, and not a place javac does not check for raw types.
fn whole_type(node: Node) -> bool {
    let Some(holder) = parent(node) else { return false };
    match holder.kind() {
        "generic_type" => holder.named_child(0) != Some(node),
        "scoped_type_identifier" | "type_parameter" | "cast_expression" | "class_literal" | "method_reference" | "annotation" | "marker_annotation" | "import_declaration" => false,
        // `x instanceof List` is not checked; the pattern `x instanceof List l` is.
        "instanceof_expression" => holder.child_by_field_name("right") != Some(node) || holder.child_by_field_name("name").is_some(),
        _ => true,
    }
}

/// The name javac prints for a raw type at `node`, when it is one: the simple name, with the classes around
/// it for a class that is not static. A class that is not static also counts as raw when it is written through
/// a generic outer class without type arguments, `Outer.Inner`.
fn raw_name(index: &TypeIndex, resolver: &Resolver, file: &SourceFile, node: Node) -> Option<String> {
    let class = resolver.class_name(node, file.text_of(node))?;
    index.get(&class)?;
    let through_raw_outer = node.kind() == "scoped_type_identifier"
        && node.child(0).is_some_and(|first| first.kind() != "generic_type")
        && outer(index, &class).is_some_and(|around| index.generic(around));
    if !index.generic(&class) && !through_raw_outer {
        return None;
    }
    // A class that is not static is printed after the classes around it, up to the first static one.
    let simple = |name: &str| name.rsplit('.').next().unwrap_or(name).to_string();
    let mut shown = simple(&class);
    let mut current = class.as_str();
    while let Some(around) = outer(index, current) {
        shown = format!("{}.{shown}", simple(around));
        current = around;
    }
    Some(shown)
}

/// The class around an inner class.
fn outer<'n>(index: &TypeIndex, name: &'n str) -> Option<&'n str> {
    name.rsplit_once('.').map(|(outer, _)| outer).filter(|_| inner(index, name))
}

/// Whether a class has an instance of the class around it: a member class that is not static, in a class.
fn inner(index: &TypeIndex, name: &str) -> bool {
    let Some(info) = index.get(name) else { return false };
    let around = name.rsplit_once('.').and_then(|(outer, _)| index.get(outer));
    !is_static(info) && info.outer_instance != Some(false) && around.is_some_and(|around| !around.is_interface)
}

fn last_segment(node: Node) -> Node {
    if node.kind() == "scoped_type_identifier" { crate::engine::source::named_children(node).last().copied().unwrap_or(node) } else { node }
}

fn is_static(info: &ClassInfo) -> bool {
    info.is_interface || info.flags & (flag::STATIC | flag::ENUM | flag::RECORD) != 0
}

/// A component of a record: `record R(List items)`.
fn is_record_component(node: Node) -> bool {
    parent(node).and_then(parent).and_then(parent).is_some_and(|header| header.kind() == "record_declaration")
        && parent(node).is_some_and(|holder| holder.kind() == "formal_parameter")
}
