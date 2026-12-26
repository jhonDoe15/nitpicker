use crate::engine::finding::Finding;
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::nodes::sitter::each_child;
use crate::engine::source::{SourceFile, children, named_children};
use crate::java::fields::Fields;
use tree_sitter::Node;

mod shapes;
pub use shapes::*;

/// The declarations that own a method body: methods, constructors and compact record constructors.
pub const METHODS: &[&str] = &[
    "method_declaration",
    "constructor_declaration",
    "compact_constructor_declaration",
];

pub const TYPE_SCOPES: &[&str] = &[
    "class_declaration",
    "interface_declaration",
    "annotation_type_declaration",
    "enum_declaration",
    "record_declaration",
    "object_creation_expression",
];

/// The node kinds tree-sitter-java's grammar lets hold a `modifiers` child, and `ERROR`, which may hold anything.
const WITH_MODIFIERS: &[&str] = &[
    "annotation_type_declaration",
    "annotation_type_element_declaration",
    "catch_formal_parameter",
    "class_declaration",
    "compact_constructor_declaration",
    "constant_declaration",
    "constructor_declaration",
    "enhanced_for_statement",
    "enum_constant",
    "enum_declaration",
    "field_declaration",
    "formal_parameter",
    "interface_declaration",
    "local_variable_declaration",
    "method_declaration",
    "record_declaration",
    "resource",
    "spread_parameter",
    "ERROR",
];

/// The `modifiers` child of a declaration. Other nodes, such as a class body or a block, are not read child by child,
/// so a walk up from a node through a class with thousands of members stays linear.
pub fn modifiers(declaration: Node<'_>) -> Option<Node<'_>> {
    if !WITH_MODIFIERS.contains(&declaration.kind()) {
        return None;
    }
    each_child(declaration).find(|child| child.kind() == "modifiers")
}

pub fn has_modifier(declaration: Node, keyword: &str) -> bool {
    modifiers(declaration).is_some_and(|m| each_child(m).any(|child| child.kind() == keyword))
}

/// Checkstyle's ScopeUtil.isInInterfaceOrAnnotationBlock: the nearest type scope decides.
pub fn in_interface_or_annotation(node: Node) -> bool {
    let mut current = crate::engine::source::parent(node);
    while let Some(parent) = current {
        if TYPE_SCOPES.contains(&parent.kind()) {
            return matches!(parent.kind(), "interface_declaration" | "annotation_type_declaration");
        }
        current = crate::engine::source::parent(parent);
    }
    false
}

pub fn annotation_names<'f>(file: &'f SourceFile, declaration: Node) -> Vec<&'f str> {
    modifiers(declaration).map_or_default(|m| {
        each_child(m)
            .filter(|child| matches!(child.kind(), "marker_annotation" | "annotation"))
            .filter_map(|annotation| annotation.field("name"))
            .map(|name| file.text_of(name))
            .collect()
    })
}

/// The name of a record component; that of a variable arity one sits one level down.
pub fn component_name(component: Node<'_>) -> Option<Node<'_>> {
    match component.kind() {
        "formal_parameter" => component.child_by_field_name("name"),
        "spread_parameter" => children(component)
            .into_iter()
            .find(|part| part.kind() == "variable_declarator")
            .and_then(|declarator| declarator.child_by_field_name("name")),
        _ => None,
    }
}

pub fn report(out: &mut Vec<Finding>, file: &SourceFile, at: Node, rule: &str, message: String) {
    out.push(Finding {
        file: file.path.clone(),
        line: file.line(at),
        column: file.column(at),
        rule: rule.to_string(),
        message,
        symbol: None,
        priority: None,
        arguments: None,
        end: None,
    });
}

pub fn declarators(declaration: Node<'_>) -> Vec<Node<'_>> {
    children(declaration)
        .into_iter()
        .filter(|child| child.kind() == "variable_declarator")
        .collect()
}

/// Whether the array of a variable arity parameter may be null: `Object @Nullable ... rest`, an annotation NullAway
/// reads as "may be null" written before the `...`, which the grammar does not see.
pub fn spread_marked_nullable(file: &SourceFile, parameter: Node) -> bool {
    if parameter.kind() != "spread_parameter" {
        return false;
    }
    let parts = children(parameter);
    let Some(kind) = parts
        .iter()
        .find(|part| part.is_named() && !matches!(part.kind(), "modifiers" | "variable_declarator"))
    else {
        return false;
    };
    let Some((found, _)) = crate::java::annotations_run::before_spread(&file.text, kind.end_byte()) else {
        return false;
    };
    found.iter().any(|written| {
        matches!(
            file.text[written.name.0..written.name.1]
                .rsplit('.')
                .next()
                .map(str::trim),
            Some("Nullable" | "CheckForNull" | "ParametricNullness")
        )
    })
}

/// Whether a declaration carries an annotation that NullAway reads as "may be null". An annotation that can
/// only sit on a type (JSpecify's, the Checker Framework's) marks the elements when the type is an array.
pub fn marked_nullable(file: &SourceFile, declaration: Node) -> bool {
    let nullable = |name: &str| {
        matches!(
            name.rsplit('.').next(),
            Some("Nullable" | "CheckForNull" | "ParametricNullness")
        )
    };
    let named = |annotation: Node| {
        matches!(annotation.kind(), "marker_annotation" | "annotation")
            && annotation
                .child_by_field_name("name")
                .is_some_and(|name| nullable(file.text_of(name)))
    };
    let kind = declaration.child_by_field_name("type");
    // Written on the type itself: before a method's return type, on an array's brackets, inside a qualified name.
    let on_brackets = kind
        .filter(|kind| kind.kind() == "array_type")
        .and_then(|kind| kind.child_by_field_name("dimensions"))
        .is_some_and(|dimensions| children(dimensions).into_iter().next().is_some_and(named));
    let qualified = kind.map(|kind| {
        if kind.kind() == "generic_type" {
            kind.child(0).unwrap_or(kind)
        } else {
            kind
        }
    });
    let in_name = qualified
        .filter(|kind| kind.kind() == "scoped_type_identifier")
        .is_some_and(|kind| children(kind).into_iter().any(named));
    if on_brackets || in_name {
        return true;
    }
    let array = kind.is_some_and(|kind| kind.kind() == "array_type")
        || children(declaration)
            .iter()
            .any(|part| part.kind() == "variable_declarator" && part.child_by_field_name("dimensions").is_some());
    let on_types = || {
        file.text.contains("import org.jspecify.annotations.Nullable;")
            || file
                .text
                .contains("import org.checkerframework.checker.nullness.qual.Nullable;")
    };
    let marked = annotation_names(file, declaration).iter().any(|name| nullable(name))
        || children(declaration).into_iter().any(named);
    marked && !(array && on_types())
}

/// Whether `path` is one of `roots` or inside one.
pub(crate) fn under_any(path: &str, roots: &[std::path::PathBuf]) -> bool {
    roots.iter().any(|root| std::path::Path::new(path).starts_with(root))
}

/// The method or constructor around a node, crossing class bodies.
pub fn enclosing_method(node: Node) -> Option<Node> {
    crate::engine::source::ancestor(node, METHODS)
}

/// Whether the node is the body of an anonymous class: of a `new` expression or of an enum constant.
pub fn is_anonymous_body(node: Node) -> bool {
    let holder = crate::engine::source::parent(node);
    node.kind() == "class_body"
        && holder.is_some_and(|holder| matches!(holder.kind(), "object_creation_expression" | "enum_constant"))
}

/// The name a method call calls, or nothing for a node that is not a call.
pub fn call_name<'f>(file: &'f SourceFile, call: Node) -> &'f str {
    if call.tag() != "method_invocation" {
        return "";
    }
    call.child_by_field_name("name")
        .map_or_default(|name| file.text_of(name))
}

/// Whether the node is a method call of one of these names.
pub fn is_call_named(file: &SourceFile, call: Node, names: &[&str]) -> bool {
    call.tag() == "method_invocation" && names.contains(&call_name(file, call))
}

/// The last part of a dotted name.
pub fn simple_name(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or(name)
}

/// The body of a class declaration or of an anonymous class.
pub fn class_body(class: Node) -> Option<Node> {
    class
        .child_by_field_name("body")
        .or_else(|| children(class).into_iter().find(|part| part.kind() == "class_body"))
}

/// The arguments of a call, class creation or annotation, without comments. An annotation gives its
/// `element_value_pair`s, or its one bare value.
pub fn arguments(call: Node<'_>) -> Vec<Node<'_>> {
    let list = call.child_by_field_name("arguments").map_or_default(named_children);
    list.into_iter()
        .filter(|part| !part.kind().ends_with("comment"))
        .collect()
}

/// The Levenshtein distance between two names.
pub fn edit_distance(from: &str, to: &str) -> usize {
    let (from, to): (Vec<char>, Vec<char>) = (from.chars().collect(), to.chars().collect());
    let mut row: Vec<usize> = (0..=to.len()).collect();
    for (at, letter) in from.iter().enumerate() {
        let mut next = vec![at + 1];
        for (place, other) in to.iter().enumerate() {
            next.push(
                (usize::from(letter != other) + row[place])
                    .min(row[place + 1] + 1)
                    .min(next[place] + 1),
            );
        }
        row = next;
    }
    row[to.len()]
}

/// A whole number as `java.text.MessageFormat` writes it, with grouping separators.
pub fn grouped(number: usize) -> String {
    let digits = number.to_string();
    let mut out = String::new();
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}
