//! The places where Lombok rewrites code the programmer wrote in a way the engine does not model: Error Prone's checks
//! see the rewritten trees there, so a run sends such files to Error Prone instead of guessing. Lombok adds members as
//! well; those come from the build's class files (`types::compiled`) and are not listed here.
use super::Context;
use super::javadoc::comment_before;
use crate::engine::source::{children, parent, walk};
use crate::java::helpers::{declarators, has_modifier, modifiers};
use tree_sitter::Node;

/// One use of a rewriting feature: where it is written and its name.
pub struct Rewrite {
    pub at: usize,
    pub feature: &'static str,
}

/// Annotations whose handler rewrites the written code around them, by the name Lombok gives them.
/// Annotations whose rewrite `lombok_wrapping` and `types::lombok_locks` model.
const WRAPPING: &[&str] = &[
    "lombok.SneakyThrows",
    "lombok.Cleanup",
    "lombok.Synchronized",
    "lombok.Locked",
    "lombok.Locked.Read",
    "lombok.Locked.Write",
];
const REWRITING: &[(&str, &str)] = &[
    ("lombok.experimental.ExtensionMethod", "ExtensionMethod"),
    ("lombok.experimental.Helper", "Helper"),
];
/// Annotations that make Lombok write accessors whose doc comment it takes from the field's, rewriting the field's.
const ACCESSORS: &[&str] = &[
    "lombok.Getter",
    "lombok.Setter",
    "lombok.Data",
    "lombok.Value",
    "lombok.experimental.Value",
    "lombok.With",
    "lombok.experimental.Wither",
    "lombok.experimental.WithBy",
    "lombok.Builder",
    "lombok.experimental.SuperBuilder",
    "lombok.SuperBuilder",
];
/// What a class-level accessor annotation leaves without an accessor, besides static fields and `$` names.
#[derive(Clone, Copy)]
enum Skips {
    Nothing,
    Final,
    InitializedFinal,
}
/// The class-level accessor annotations with the fields their handler skips.
const CLASS_ACCESSORS: &[(&str, Skips)] = &[
    ("lombok.Getter", Skips::Nothing),
    ("lombok.Data", Skips::Nothing),
    ("lombok.Value", Skips::Nothing),
    ("lombok.experimental.Value", Skips::Nothing),
    // HandleSetter skips final fields.
    ("lombok.Setter", Skips::Final),
    // HandleWith, HandleBuilder and HandleSuperBuilder skip final fields that have an initializer.
    ("lombok.With", Skips::InitializedFinal),
    ("lombok.experimental.Wither", Skips::InitializedFinal),
    ("lombok.experimental.WithBy", Skips::InitializedFinal),
    ("lombok.Builder", Skips::InitializedFinal),
    ("lombok.experimental.SuperBuilder", Skips::InitializedFinal),
    ("lombok.SuperBuilder", Skips::InitializedFinal),
];
/// Other Lombok annotations this module looks at: `NonNull`, and the ones that take `onX` arguments.
const OTHERS: &[&str] = &[
    "lombok.NonNull",
    "lombok.Builder.Default",
    "lombok.Singular",
    "lombok.AllArgsConstructor",
    "lombok.NoArgsConstructor",
    "lombok.RequiredArgsConstructor",
    "lombok.EqualsAndHashCode",
];
const ON_X: &[&str] = &[
    "onMethod",
    "onMethod_",
    "onParam",
    "onParam_",
    "onConstructor",
    "onConstructor_",
];
const TYPES: &[&str] = &[
    "class_declaration",
    "enum_declaration",
    "record_declaration",
    "interface_declaration",
];

/// The full name of an annotation as written: resolved through the file's imports; a written name stands for itself
/// when nothing resolves it.
fn full_name(context: &Context, annotation: Node) -> Option<String> {
    let written = context.text(annotation.child_by_field_name("name")?);
    let resolved = context
        .resolver
        .class_name(annotation, written)
        .map(|name| name.replace('$', "."));
    if let Some(name) = resolved.filter(|name| name.starts_with("lombok.")) {
        return Some(name);
    }
    let mut segments = written.split('.');
    let first = segments.next()?;
    let rest: Vec<&str> = segments.collect();
    let outer = match context.resolver.scope.single.get(first) {
        Some(imported) => imported.clone(),
        None if written.starts_with("lombok.") => return Some(written.to_string()),
        None => on_demand(context, first),
    };
    Some(
        std::iter::once(outer.as_str())
            .chain(rest)
            .collect::<Vec<_>>()
            .join("."),
    )
}

/// What a simple name stands for through Lombok's on-demand and static imports: a Lombok annotation this module
/// knows, else the name in the `lombok` package when any import reaches into Lombok (a guess that can only list more).
fn on_demand(context: &Context, first: &str) -> String {
    let scope = &context.resolver.scope;
    let lombok = |owner: &&String| owner.starts_with("lombok");
    let statics = scope.static_single.get(first).into_iter().flatten().filter(lombok);
    let wide = scope.on_demand.iter().chain(&scope.static_on_demand).filter(lombok);
    let owners: Vec<&String> = statics.chain(wide).collect();
    let known = |name: &String| {
        let name = name.as_str();
        REWRITING.iter().any(|(full, _)| *full == name)
            || WRAPPING.contains(&name)
            || ACCESSORS.contains(&name)
            || OTHERS.contains(&name)
    };
    let candidates: Vec<String> = owners.iter().map(|owner| format!("{owner}.{first}")).collect();
    match candidates.iter().find(|name| known(name)) {
        Some(name) => name.clone(),
        None if !candidates.is_empty() => format!("lombok.{first}"),
        None => first.to_string(),
    }
}

fn annotations(node: Node) -> Vec<Node> {
    let parts = modifiers(node).map(children).unwrap_or_default();
    parts
        .into_iter()
        .filter(|part| matches!(part.kind(), "marker_annotation" | "annotation"))
        .collect()
}

/// Whether the annotation names one of `names`.
pub(super) fn named(context: &Context, annotation: Node, names: &[&str]) -> bool {
    full_name(context, annotation).is_some_and(|name| names.contains(&name.as_str()))
}

/// The argument names of an annotation: `onMethod_ = ...` gives `onMethod_`.
fn argument_names(context: &Context, annotation: Node) -> Vec<String> {
    let Some(list) = annotation.child_by_field_name("arguments") else {
        return Vec::new();
    };
    let pairs = children(list)
        .into_iter()
        .filter(|part| part.kind() == "element_value_pair");
    pairs
        .filter_map(|pair| pair.child_by_field_name("key"))
        .map(|key| context.text(key).to_string())
        .collect()
}

fn lazy(context: &Context, annotation: Node) -> bool {
    let Some(list) = annotation.child_by_field_name("arguments") else {
        return false;
    };
    let pairs = children(list)
        .into_iter()
        .filter(|part| part.kind() == "element_value_pair");
    let lazy = pairs.filter(|pair| {
        pair.child_by_field_name("key")
            .is_some_and(|key| context.text(key) == "lazy")
    });
    lazy.filter_map(|pair| pair.child_by_field_name("value"))
        .any(|value| context.text(value) != "false")
}

/// Whether a field or its class carries an annotation that makes Lombok write accessors from the field. A field
/// annotation always asks for one; a class annotation does not for the fields its handler skips.
pub(super) fn asks_for_accessors(context: &Context, field: Node) -> bool {
    if annotations(field)
        .into_iter()
        .any(|annotation| named(context, annotation, ACCESSORS))
    {
        return true;
    }
    let Some(class) = parent(field)
        .and_then(parent)
        .filter(|class| TYPES.contains(&class.kind()))
    else {
        return false;
    };
    // Interface fields are implicitly static.
    if has_modifier(field, "static") || class.kind() == "interface_declaration" {
        return false;
    }
    let is_final = has_modifier(field, "final");
    let written = |skips: Skips, declarator: Node| {
        let name = declarator
            .child_by_field_name("name")
            .map(|name| context.text(name))
            .unwrap_or_default();
        // Every class-level handler skips names starting with `$`.
        if name.starts_with('$') {
            return false;
        }
        match skips {
            Skips::Nothing => true,
            Skips::Final => !is_final,
            Skips::InitializedFinal => !(is_final && declarator.child_by_field_name("value").is_some()),
        }
    };
    annotations(class).into_iter().any(|annotation| {
        let Some(name) = full_name(context, annotation) else {
            return false;
        };
        let Some((_, skips)) = CLASS_ACCESSORS.iter().find(|(full, _)| *full == name) else {
            return false;
        };
        declarators(field)
            .into_iter()
            .any(|declarator| written(*skips, declarator))
    })
}

/// Whether the class carries `@Builder` or `@SuperBuilder` itself, so its builder setters come from its fields.
pub(super) fn builds_fields(context: &Context, class: Node) -> bool {
    annotations(class).into_iter().any(|annotation| {
        named(
            context,
            annotation,
            &[
                "lombok.Builder",
                "lombok.experimental.SuperBuilder",
                "lombok.SuperBuilder",
            ],
        )
    })
}

/// Whether the field carries `@Singular`: its builder methods copy no doc comment.
pub(super) fn singular(context: &Context, field: Node) -> bool {
    annotations(field)
        .into_iter()
        .any(|annotation| named(context, annotation, &["lombok.Singular"]))
}

/// The initializer `@Builder.Default` moves out of a field into a static method Lombok writes, which carries
/// `@SuppressWarnings("all")`: Error Prone reports nothing inside it. Its byte range; none when the engine does not
/// model the move (a static field, a field named with `$` that Lombok's builders skip, several declarators, no
/// `@Builder` or `@SuperBuilder` on the class, `@Singular`,
/// or a configuration without the suppression).
pub(super) fn moved_initializer(context: &Context, annotation: Node) -> Option<(usize, usize)> {
    let field = parent(annotation)
        .filter(|holder| holder.kind() == "modifiers")
        .and_then(parent)
        .filter(|field| field.kind() == "field_declaration")?;
    let class = parent(field)
        .and_then(parent)
        .filter(|class| matches!(class.kind(), "class_declaration" | "enum_declaration"))?;
    let declarators = crate::java::helpers::declarators(field);
    let static_field =
        modifiers(field).is_some_and(|list| children(list).iter().any(|part| context.text(*part) == "static"));
    let dollar = declarators
        .first()
        .and_then(|declarator| declarator.child_by_field_name("name"))
        .is_some_and(|name| context.text(name).starts_with('$'));
    if declarators.len() != 1 || dollar || static_field || !builds_fields(context, class) || singular(context, field) {
        return None;
    }
    let value = declarators[0].child_by_field_name("value")?;
    super::lombok_config::suppresses_warnings(&context.file.path).filter(|suppressed| *suppressed)?;
    Some((value.start_byte(), value.end_byte()))
}

/// Whether `@Builder.Default` moves the initializer of this field declaration out of it (`moved_initializer`).
pub(super) fn moves_initializer(context: &Context, field: Node) -> bool {
    let default = |annotation: &Node| full_name(context, *annotation).as_deref() == Some("lombok.Builder.Default");
    context.resolver.index.lombok
        && annotations(field)
            .iter()
            .filter(|annotation| default(annotation))
            .any(|annotation| moved_initializer(context, *annotation).is_some())
}

/// The ranges of all the initializers `@Builder.Default` moves in a file.
pub fn moved_initializers(context: &Context, root: Node) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    walk(root, |node| {
        if matches!(node.kind(), "marker_annotation" | "annotation")
            && full_name(context, node).as_deref() == Some("lombok.Builder.Default")
        {
            found.extend(moved_initializer(context, node));
        }
    });
    found
}

/// Whether a parameter carries `lombok.NonNull` among its modifiers.
pub(super) fn non_null(context: &Context, parameter: Node) -> bool {
    annotations(parameter)
        .into_iter()
        .any(|annotation| named(context, annotation, &["lombok.NonNull"]))
}

/// A `@NonNull` whose null check the engine does not model (`lombok_nonnull`).
fn non_null_unmodelled(context: &Context, annotation: Node) -> bool {
    use super::lombok_nonnull::{Placement, modelled, placement};
    if super::lombok_nonnull::shares_qualified_name(context) {
        return true;
    }
    match placement(annotation) {
        Placement::Parameter(parameter) => parent(parameter)
            .and_then(parent)
            .is_none_or(|method| !modelled(context, method)),
        Placement::Nothing => false,
        Placement::Unmodelled => true,
    }
}

/// A field with a doc comment whose rewrite by Lombok the engine cannot tell (`lombok_javadoc`).
fn documented_accessor_field(context: &Context, field: Node) -> bool {
    let Some(written) = comment_before(context, field) else {
        return false;
    };
    let Some(comment) = super::doc::Comment::of(context.text(written), written.start_byte()) else {
        return false;
    };
    matches!(
        super::lombok_javadoc::field_doc(context, field, &comment),
        super::lombok_javadoc::FieldDoc::Unknown
    )
}

/// Every place in the file where Lombok rewrites written code that the engine does not model.
pub fn rewrites(context: &Context, root: Node) -> Vec<Rewrite> {
    let mut found = Vec::new();
    walk(root, |node| match node.kind() {
        "marker_annotation" | "annotation" => {
            let Some(name) = full_name(context, node) else { return };
            if let Some((_, feature)) = REWRITING.iter().find(|(full, _)| *full == name) {
                found.push(Rewrite {
                    at: node.start_byte(),
                    feature,
                });
            }
            if !name.starts_with("lombok.") {
                return;
            }
            if name == "lombok.Builder.Default" && moved_initializer(context, node).is_none() {
                found.push(Rewrite {
                    at: node.start_byte(),
                    feature: "Builder.Default",
                });
            }
            if name == "lombok.NonNull" && non_null_unmodelled(context, node) {
                found.push(Rewrite {
                    at: node.start_byte(),
                    feature: "NonNull",
                });
            }
            if name == "lombok.Getter" && lazy(context, node) {
                found.push(Rewrite {
                    at: node.start_byte(),
                    feature: "Getter(lazy)",
                });
            }
            if argument_names(context, node)
                .iter()
                .any(|key| ON_X.contains(&key.as_str()))
            {
                found.push(Rewrite {
                    at: node.start_byte(),
                    feature: "onX",
                });
            }
        }
        "local_variable_declaration" | "enhanced_for_statement" => {
            let written = node.child_by_field_name("type").map(|kind| context.text(kind));
            let lombok = |written: &str| context.resolver.lombok_name(written, "var");
            let inferred = context.resolver.index.lombok && written.is_some_and(lombok);
            if inferred && modifiers(node).is_some_and(|list| list.child_count() > 0) {
                found.push(Rewrite {
                    at: node.start_byte(),
                    feature: "var",
                });
            }
        }
        "field_declaration" if documented_accessor_field(context, node) => {
            found.push(Rewrite {
                at: node.start_byte(),
                feature: "Javadoc",
            });
        }
        _ => {}
    });
    found
}
