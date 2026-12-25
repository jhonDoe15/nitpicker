//! Which Lombok annotations the lint can answer for. What Lombok writes comes from the class files (`--classes`), so
//! an annotation is modelled when it only adds members, or leaves the code it is on as written.
use super::Lint;
use crate::java::types::scope::Resolver;
use tree_sitter::Node;

const PACKAGE: &str = "lombok.";
const LOGGERS: &str = "lombok.extern.";
/// `@Delegate` warns once for each method it writes, `@ExtensionMethod` changes which method a call means, and an
/// annotation not listed here may do either.
const MODELLED: &[&str] = &[
    "AllArgsConstructor",
    "Builder",
    "Builder.Default",
    "Builder.ObtainVia",
    "Cleanup",
    "Data",
    "EqualsAndHashCode",
    "EqualsAndHashCode.Exclude",
    "EqualsAndHashCode.Include",
    "Generated",
    "Getter",
    "NoArgsConstructor",
    "NonNull",
    "RequiredArgsConstructor",
    "Setter",
    "Singular",
    "SneakyThrows",
    "Synchronized",
    "ToString",
    "ToString.Exclude",
    "ToString.Include",
    "Value",
    "With",
    "experimental.Accessors",
    "experimental.FieldDefaults",
    "experimental.FieldNameConstants",
    "experimental.FieldNameConstants.Exclude",
    "experimental.FieldNameConstants.Include",
    "experimental.NonFinal",
    "experimental.PackagePrivate",
    "experimental.StandardException",
    "experimental.SuperBuilder",
    "experimental.Tolerate",
    "experimental.UtilityClass",
    "experimental.Wither",
    "Locked",
    "Locked.Read",
    "Locked.Write",
];

/// The first annotation of the file whose effect on the lint is not modelled.
pub fn unmodelled<'t>(lint: &Lint<'t>) -> Option<Node<'t>> {
    let mut found = None;
    crate::engine::source::walk(lint.file.tree.root_node(), |node| {
        if found.is_none()
            && matches!(node.kind(), "annotation" | "marker_annotation")
            && !modelled(lint.resolver, node)
        {
            found = Some(node);
        }
    });
    found
}

fn modelled(resolver: &Resolver, annotation: Node) -> bool {
    let Some(name) = annotation.child_by_field_name("name") else {
        return true;
    };
    let Some(class) = resolver.class_name(name, resolver.file.text_of(name)) else {
        return true;
    };
    let Some(short) = class.strip_prefix(PACKAGE) else {
        return true;
    };
    // A lazy getter moves the initializer of its field into a method that suppresses warnings.
    let lazy = short == "Getter"
        && annotation
            .child_by_field_name("arguments")
            .is_some_and(|given| resolver.file.text_of(given).contains("lazy"));
    !lazy && (class.starts_with(LOGGERS) || MODELLED.contains(&short))
}
