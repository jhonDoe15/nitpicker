//! Types as a field, a clause or a bound wrote them, wildcards kept, with the text javac prints for them.
use super::super::Context;
use super::super::hierarchy::simple_name;
use crate::engine::source::{children, named_children, parent};
use crate::java::types::model::{OBJECT, Type};
use crate::java::types::scope::type_parameter;
use std::fmt::Write as _;
use tree_sitter::Node;

/// Where a type variable is declared: the start of its `type_parameter` node, or a class the file does not hold.
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum Decl {
    Source(usize),
    Index(String, String),
}

#[derive(Clone)]
pub enum Written {
    Primitive(String),
    /// The class, its type arguments unless it is raw, and the text javac prints for it.
    Class(String, Option<Vec<Argument>>, String),
    /// The element type, and the type-use annotations of this dimension as the type's text shows them.
    Array(Box<Written>, String),
    Variable(String, Decl),
}

#[derive(Clone)]
pub enum Argument {
    Is(Written),
    Extends(Written),
    /// `?` or `? super X`, with the text javac prints for it.
    Open(String),
}

impl Written {
    pub fn array(element: Written) -> Written {
        Written::Array(Box::new(element), String::new())
    }
}

/// The text javac's `Type.toString` gives: the innermost element type, then each dimension from the outermost with
/// its annotations.
pub fn text(written: &Written) -> String {
    match written {
        Written::Primitive(name) | Written::Variable(name, _) => name.clone(),
        Written::Class(_, _, shown) => shown.clone(),
        Written::Array(..) => {
            let mut dimensions = String::new();
            let mut current = written;
            while let Written::Array(element, annotations) = current {
                if !annotations.is_empty() {
                    let _ = write!(dimensions, " {annotations} ");
                }
                dimensions.push_str("[]");
                current = element;
            }
            format!("{}{dimensions}", text(current))
        }
    }
}

/// The same type with type-use annotations on its innermost element type, written before the simple name of a
/// class as javac prints an annotated class type. Variables and primitives are left as they are.
pub fn annotated(written: Written, annotations: &[String]) -> Written {
    if annotations.is_empty() {
        return written;
    }
    match written {
        Written::Array(element, own) => Written::Array(Box::new(annotated(*element, annotations)), own),
        Written::Class(name, given, shown) => {
            let base_end = if given.is_some() && shown.ends_with('>') {
                arguments_start(&shown).unwrap_or(shown.len())
            } else {
                shown.len()
            };
            let at = last_dot(&shown[..base_end]).map_or(0, |dot| dot + 1);
            let shown = format!("{}{} {}", &shown[..at], annotations.join(" "), &shown[at..]);
            Written::Class(name, given, shown)
        }
        other => other,
    }
}

/// Where the type arguments that end a printed class start.
fn arguments_start(shown: &str) -> Option<usize> {
    let mut depth = 0;
    for (at, character) in shown.char_indices().rev() {
        match character {
            '>' => depth += 1,
            '<' => {
                depth -= 1;
                if depth == 0 {
                    return Some(at);
                }
            }
            _ => {}
        }
    }
    None
}

fn last_dot(base: &str) -> Option<usize> {
    let mut depth = 0;
    let mut found = None;
    for (at, character) in base.char_indices() {
        match character {
            '<' => depth += 1,
            '>' => depth -= 1,
            '.' if depth == 0 => found = Some(at),
            _ => {}
        }
    }
    found
}

/// The type-use annotations among a node's annotation children, as a type's text shows them.
fn annotation_texts(context: &Context, node: Node) -> Vec<String> {
    super::super::type_use::annotations_in(node)
        .into_iter()
        .filter_map(|annotation| super::super::type_use::type_annotation(context, annotation))
        .collect()
}

pub fn shown(name: &str, arguments: Option<&Vec<Argument>>) -> String {
    let Some(arguments) = arguments else {
        return name.to_string();
    };
    let parts: Vec<String> = arguments
        .iter()
        .map(|argument| match argument {
            Argument::Is(kind) => text(kind),
            Argument::Extends(kind) => format!("? extends {}", text(kind)),
            Argument::Open(written) => written.clone(),
        })
        .collect();
    format!("{name}<{}>", parts.join(","))
}

fn arguments(context: &Context, list: Node) -> Option<Vec<Argument>> {
    named_children(list)
        .into_iter()
        .filter(|part| !part.kind().ends_with("comment"))
        .map(|part| {
            if part.kind() != "wildcard" {
                return written(context, part).map(Argument::Is);
            }
            let bound = named_children(part)
                .into_iter()
                .rev()
                .find(|inner| !inner.kind().ends_with("annotation"));
            let lower = children(part).iter().any(|word| word.kind() == "super");
            match bound {
                Some(bound) if lower => Some(Argument::Open(format!("? super {}", text(&written(context, bound)?)))),
                Some(bound) => written(context, bound).map(Argument::Extends),
                None => Some(Argument::Open("?".to_string())),
            }
        })
        .collect()
}

pub fn written(context: &Context, node: Node) -> Option<Written> {
    match node.kind() {
        "integral_type" | "floating_point_type" | "boolean_type" | "void_type" => {
            Some(Written::Primitive(context.text(node).to_string()))
        }
        "array_type" => {
            let element = written(context, node.child_by_field_name("element")?)?;
            Some(with_dimensions(
                context,
                element,
                node.child_by_field_name("dimensions"),
            ))
        }
        "annotated_type" => {
            let kind = written(
                context,
                named_children(node)
                    .into_iter()
                    .rev()
                    .find(|part| !part.kind().ends_with("annotation"))?,
            )?;
            Some(annotated(kind, &annotation_texts(context, node)))
        }
        "generic_type" => {
            let parts = named_children(node);
            let base = written(context, *parts.first()?)?;
            let given = arguments(context, *parts.iter().find(|part| part.kind() == "type_arguments")?)?;
            let Written::Class(name, _, outer) = base else {
                return None;
            };
            let print = shown(&outer, Some(&given));
            Some(Written::Class(name, Some(given), print))
        }
        "type_identifier" | "scoped_type_identifier" => match context.resolver.symbolic().type_node(node)? {
            Type::Variable(name) => {
                let at = type_parameter(context.file, node, &name)?.start_byte();
                Some(Written::Variable(name, Decl::Source(at)))
            }
            Type::Class(name, _) => {
                let outer = named_children(node)
                    .into_iter()
                    .find(|part| part.kind() == "generic_type")
                    .and_then(|outer| written(context, outer));
                let print = match outer {
                    Some(outer) => format!("{}.{}", text(&outer), simple_name(&name)),
                    None => implicit_outer(context, node, &name),
                };
                let marks = if node.kind() == "scoped_type_identifier" {
                    annotation_texts(context, node)
                } else {
                    Vec::new()
                };
                Some(annotated(Written::Class(name, None, print), &marks))
            }
            _ => None,
        },
        _ => None,
    }
}

/// An element type with the brackets of a `dimensions` node, the first pair being the outermost array.
pub fn with_dimensions(context: &Context, element: Written, dimensions: Option<Node>) -> Written {
    let mut groups: Vec<Vec<String>> = Vec::new();
    let mut pending = Vec::new();
    for part in dimensions.map_or_default(children) {
        if matches!(part.kind(), "annotation" | "marker_annotation") {
            pending.extend(super::super::type_use::type_annotation(context, part));
        } else if part.kind() == "[" {
            groups.push(std::mem::take(&mut pending));
        }
    }
    groups
        .into_iter()
        .rev()
        .fold(element, |kind, marks| Written::Array(Box::new(kind), marks.join(" ")))
}

/// The text javac prints for a class named without its outer type: an inner class of a generic class shows the
/// outer class with its type variables.
fn implicit_outer(context: &Context, node: Node, name: &str) -> String {
    let index = context.resolver.index;
    let Some((outer, _)) = name.rsplit_once('.') else {
        return name.to_string();
    };
    let inner = index.get(name);
    let Some(holder) = index.get(outer) else {
        return name.to_string();
    };
    if inner.is_none_or(|info| {
        info.flags & crate::java::types::model::flag::STATIC != 0
            || info.is_interface
            || info.flags & (crate::java::types::model::flag::ENUM | crate::java::types::model::flag::RECORD) != 0
    }) {
        return name.to_string();
    }
    let inside = crate::java::types::scope::enclosing_types(context.resolver.scope, node)
        .iter()
        .any(|class| class == outer);
    if !inside
        || holder.is_interface
        || holder.type_parameters.is_empty()
        || parent(node).is_some_and(|above| above.kind() == "scoped_type_identifier")
    {
        return name.to_string();
    }
    let variables: Vec<String> = holder
        .type_parameters
        .iter()
        .map(|(variable, _)| variable.clone())
        .collect();
    format!("{outer}<{}>.{}", variables.join(","), simple_name(name))
}

/// The variable `Type::Variable` stands for when read from the class `scope` and the classes around it, or from
/// the declaration around `at`.
fn variable_in(context: &Context, name: &str, scope: &str, at: Option<Node>) -> Written {
    let index = context.resolver.index;
    if let Some(declared) = at.and_then(|at| type_parameter(context.file, at, name)) {
        return Written::Variable(name.to_string(), Decl::Source(declared.start_byte()));
    }
    let mut current = Some(scope.to_string());
    while let Some(class) = current {
        if index
            .get(&class)
            .is_some_and(|info| info.type_parameters.iter().any(|(own, _)| own == name))
        {
            return Written::Variable(name.to_string(), Decl::Index(class, name.to_string()));
        }
        current = class.rsplit_once('.').map(|(up, _)| up.to_string());
    }
    Written::Variable(name.to_string(), Decl::Index(scope.to_string(), name.to_string()))
}

pub fn argument_of(context: &Context, kind: &Type, scope: &str, at: Option<Node>) -> Argument {
    match kind {
        Type::Wildcard => Argument::Open("?".to_string()),
        Type::Bounded(true, bound) => {
            Argument::Open(format!("? super {}", text(&from_type_at(context, bound, scope, at))))
        }
        Type::Bounded(false, bound) => Argument::Extends(from_type_at(context, bound, scope, at)),
        other => Argument::Is(from_type_at(context, other, scope, at)),
    }
}

/// A type the index holds, read as the class `scope` sees it.
pub fn from_type(context: &Context, kind: &Type, scope: &str) -> Written {
    from_type_at(context, kind, scope, None)
}

/// A type read as the class `scope` sees it, whose variables may also be declared around the node `at`.
pub fn from_type_at(context: &Context, kind: &Type, scope: &str, at: Option<Node>) -> Written {
    match kind {
        Type::Primitive(name) => Written::Primitive((*name).to_string()),
        Type::Array(element) => Written::array(from_type_at(context, element, scope, at)),
        Type::Variable(name) => variable_in(context, name, scope, at),
        Type::Class(name, given) => {
            let given: Option<Vec<Argument>> =
                (!given.is_empty()).then(|| given.iter().map(|part| argument_of(context, part, scope, at)).collect());
            let print = shown(name, given.as_ref());
            Written::Class(name.clone(), given, print)
        }
        Type::Wildcard | Type::Bounded(..) | Type::Null => Written::Class(OBJECT.to_string(), None, OBJECT.to_string()),
    }
}

/// The bound of a type parameter the index keeps without its type arguments.
pub fn erased_bound(kind: &Type) -> Written {
    match kind {
        Type::Primitive(name) => Written::Primitive((*name).to_string()),
        Type::Array(element) => Written::array(erased_bound(element)),
        other => {
            let name = other.erased().name();
            Written::Class(name.clone(), None, name)
        }
    }
}
