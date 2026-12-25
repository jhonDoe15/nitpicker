//! When an instance `ThreadLocal` field cannot pile up values, so `ThreadLocalUsage` leaves it alone (#4070). Both
//! cases rest on what the file shows; anything it cannot rule out keeps the finding:
//! - a private field created as a plain `new ThreadLocal<>()` (so `get` stores nothing, and unlike an
//!   `InheritableThreadLocal` no thread started meanwhile copies the value), used only through `get`,
//!   `set` and `remove` anywhere in its top-level class, whose every `set` runs inside a `try` of the same method
//!   whose `finally` removes it (or sets `null`), preceded in that block only by comments and clears of other final
//!   fields of the class made by `new ThreadLocal<>()`, `new InheritableThreadLocal<>()` or `ThreadLocal.withInitial`,
//!   which cannot throw: no value outlives the call. The field carries no annotation, and its class and the classes around it none beyond
//!   `@SuppressWarnings`, `@Deprecated` and `@FunctionalInterface`, since another one may generate a getter;
//! - the class owns its only instances: an enum, or a class with only private constructors, no annotation on the
//!   class, a constructor or a field, not `Serializable` or `Cloneable`, no subclass, constructor reference or
//!   class literal of it in the file, that the file creates exactly once, in a static final field of the class
//!   itself or of a private static class nested in it (the lazy holder).
use super::Context;
use crate::engine::nodes::sitter::below_root;
use crate::engine::source::{named_children, parent, walk};
use crate::java::helpers::{has_modifier, modifiers};
use crate::java::thread_local_setters::arguments_of;
use crate::java::types::expr::{Binding, Receiver};
use crate::java::types::model::Type;
use tree_sitter::Node;

/// The field this declarator declares is safe as an instance field.
pub fn spared(context: &Context, declaration: Node, declarator: Node) -> bool {
    let Some(class) = owner(declaration) else { return false };
    let Some(name) = context.resolver.scope.names.get(&class.id()) else {
        return false;
    };
    let Some(field) = declarator.child_by_field_name("name") else {
        return false;
    };
    let field = Field {
        class,
        name,
        text: context.text(field),
        declared: field.id(),
    };
    let private = has_modifier(declaration, "private") && !annotated(declaration) && harmless_around(context, class);
    single_instances(context, &field)
        || (private && plain_creation(context, declarator) && cleared_after_every_set(context, &field))
}

/// Annotations that generate no code: any other one (Lombok `@Getter` or `@Data`, for one) may hand the field out.
const HARMLESS: [&str; 3] = ["SuppressWarnings", "Deprecated", "FunctionalInterface"];

fn annotations(member: Node) -> Vec<Node> {
    modifiers(member)
        .map(named_children)
        .unwrap_or_default()
        .into_iter()
        .filter(|part| part.kind().ends_with("annotation"))
        .collect()
}

fn annotated(member: Node) -> bool {
    !annotations(member).is_empty()
}

/// The class and every class around it carry only harmless annotations.
fn harmless_around(context: &Context, class: Node) -> bool {
    let simple = |annotation: Node| {
        annotation
            .child_by_field_name("name")
            .map(|name| context.text(name).rsplit('.').next().unwrap_or_default())
    };
    let harmless = |member: Node| {
        annotations(member)
            .into_iter()
            .all(|annotation| simple(annotation).is_some_and(|name| HARMLESS.contains(&name)))
    };
    let mut current = Some(class);
    while let Some(at) = current {
        if at.kind().ends_with("_declaration") && !harmless(at) {
            return false;
        }
        current = parent(at);
    }
    true
}

/// The field starts as `new ThreadLocal<>()` with no class body: no initial value that a `get` would store, and no
/// copy in a thread started while it is set, as an `InheritableThreadLocal` would make.
fn plain_creation(context: &Context, declarator: Node) -> bool {
    created_as(context, declarator, &["java.lang.ThreadLocal"])
}

/// The declarator's value is `new K<>()` with no class body, for `K` exactly one of `kinds`.
fn created_as(context: &Context, declarator: Node, kinds: &[&str]) -> bool {
    let Some(value) = declarator
        .child_by_field_name("value")
        .filter(|value| value.kind() == "object_creation_expression")
    else {
        return false;
    };
    let body = named_children(value).iter().any(|part| part.kind() == "class_body");
    let created = value
        .child_by_field_name("type")
        .and_then(|kind| context.resolver.type_node(kind));
    let exact = matches!(created, Some(Type::Class(name, _)) if kinds.contains(&name.as_str()));
    exact && !body
}

/// The declarator's value is a JDK `ThreadLocal` that is never null and whose `remove` and `set` do not throw.
fn jdk_thread_local(context: &Context, declarator: Node) -> bool {
    let initial = declarator
        .child_by_field_name("value")
        .filter(|value| value.kind() == "method_invocation")
        .is_some_and(|call| {
            let named = call
                .child_by_field_name("name")
                .is_some_and(|name| context.text(name) == "withInitial");
            let on = call
                .child_by_field_name("object")
                .and_then(|object| context.resolver.receiver(object));
            named && matches!(on, Some(Receiver::Static(name)) if name == "java.lang.ThreadLocal")
        });
    initial
        || created_as(
            context,
            declarator,
            &["java.lang.ThreadLocal", "java.lang.InheritableThreadLocal"],
        )
}

struct Field<'a, 't> {
    class: Node<'t>,
    name: &'a str,
    text: &'a str,
    declared: usize,
}

/// The class or enum whose body declares the field; none for an anonymous class or a record.
fn owner(declaration: Node) -> Option<Node> {
    let mut at = parent(declaration)?;
    while matches!(at.kind(), "class_body" | "enum_body" | "enum_body_declarations") {
        at = parent(at)?;
    }
    matches!(at.kind(), "class_declaration" | "enum_declaration").then_some(at)
}

/// The class that `this` stands for at a node: the nearest class or enum around it.
fn nearest_class(node: Node) -> Option<Node> {
    let mut at = parent(node)?;
    while !matches!(at.kind(), "class_body" | "enum_body") {
        at = parent(at)?;
    }
    parent(at)
}

fn single_instances(context: &Context, field: &Field) -> bool {
    let class = field.class;
    if class.kind() == "enum_declaration" {
        return true;
    }
    // A framework or generated code may create an annotated class, call an annotated private constructor, or copy
    // the object through an annotated field (Lombok `@With`).
    let index = context.resolver.index;
    let copied =
        index.is_subtype(field.name, "java.io.Serializable") || index.is_subtype(field.name, "java.lang.Cloneable");
    let body = class
        .child_by_field_name("body")
        .map(named_children)
        .unwrap_or_default();
    let constructors: Vec<&Node> = body
        .iter()
        .filter(|member| member.kind() == "constructor_declaration")
        .collect();
    let closed = constructors
        .iter()
        .all(|constructor| has_modifier(**constructor, "private") && !annotated(**constructor));
    let fields_annotated = body
        .iter()
        .any(|member| member.kind() == "field_declaration" && annotated(*member));
    if annotated(class) || fields_annotated || copied || constructors.is_empty() || !closed {
        return false;
    }
    let simple = class
        .child_by_field_name("name")
        .map(|name| context.text(name))
        .unwrap_or_default();
    let is_class = |kind: Option<Node>| matches!(kind.and_then(|kind| context.resolver.type_node(kind)), Some(Type::Class(found, _)) if found == field.name);
    // Any spelling of the simple name counts against the class, so a name the resolver misses keeps the finding.
    let may_be_class = |kind: Option<Node>| {
        is_class(kind) || kind.is_some_and(|kind| context.text(kind).rsplit('.').next() == Some(simple))
    };
    let (mut held, mut elsewhere) = (0, 0);
    walk(context.file.tree.root_node(), |node| match node.kind() {
        "object_creation_expression"
            if is_class(node.child_by_field_name("type")) && in_own_static_field(node, class) =>
        {
            held += 1
        }
        "object_creation_expression" if may_be_class(node.child_by_field_name("type")) => elsewhere += 1,
        "method_reference"
            if node
                .child(node.child_count().saturating_sub(1))
                .is_some_and(|last| last.kind() == "new")
                && may_be_class(node.named_child(0)) =>
        {
            elsewhere += 1
        }
        "class_literal" if may_be_class(node.named_child(0)) => elsewhere += 1,
        "class_declaration"
            if may_be_class(
                node.child_by_field_name("superclass")
                    .and_then(|clause| clause.named_child(0)),
            ) =>
        {
            elsewhere += 1
        }
        _ => {}
    });
    held == 1 && elsewhere == 0
}

/// Part of the initializer of a static final field of `class` itself, or of a private static class nested in it.
fn in_own_static_field(node: Node, class: Node) -> bool {
    let mut current = parent(node);
    while let Some(above) = current {
        match above.kind() {
            "field_declaration" => {
                let holder = parent(above).and_then(parent);
                let nested = |holder: Node| {
                    let private_static = holder.kind() == "class_declaration"
                        && has_modifier(holder, "private")
                        && has_modifier(holder, "static");
                    private_static
                        && parent(holder)
                            .and_then(parent)
                            .is_some_and(|outer| outer.id() == class.id())
                };
                let own = holder.is_some_and(|holder| holder.id() == class.id() || nested(holder));
                return own && has_modifier(above, "static") && has_modifier(above, "final");
            }
            "class_body" | "method_declaration" | "constructor_declaration" | "lambda_expression" => return false,
            _ => current = parent(above),
        }
    }
    false
}

/// Whether a node names the field: `Some(true)` for the field, `Some(false)` for another variable or something that
/// is no variable, `None` when the file does not say.
fn refers(context: &Context, field: &Field, node: Node) -> Option<bool> {
    let up = parent(node)?;
    let is = |part: &str| {
        up.child_by_field_name(part)
            .is_some_and(|found| found.id() == node.id())
    };
    match node.kind() {
        "identifier" if context.text(node) == field.text => {
            let named = matches!(
                up.kind(),
                "method_invocation" | "method_declaration" | "variable_declarator" | "formal_parameter"
            ) && is("name");
            if node.id() == field.declared || named || (up.kind() == "field_access" && is("field")) {
                return Some(false);
            }
            match context.resolver.binding(node, field.text)? {
                Binding::Field(_, declaring, found) => Some(declaring.name == field.name && found.name == field.text),
                Binding::Local(_) => Some(false),
            }
        }
        "field_access"
            if node
                .child_by_field_name("field")
                .is_some_and(|name| context.text(name) == field.text) =>
        {
            let this = node
                .child_by_field_name("object")
                .is_some_and(|object| object.kind() == "this");
            let nearest = nearest_class(node).filter(|_| this)?;
            if nearest.id() == field.class.id() {
                return Some(true);
            }
            // `this.f` in another class of the file names that class's own `f` when the class has one.
            let other = context.resolver.scope.names.get(&nearest.id())?;
            let (owner, _) = context.resolver.index.field(other, field.text)?;
            (owner.name != field.name).then_some(false)
        }
        _ => Some(false),
    }
}

/// `call` is `field.remove()` or `field.set(null)`.
fn clears(context: &Context, field: &Field, call: Node) -> bool {
    clear_shape(context, call)
        && call
            .child_by_field_name("object")
            .is_some_and(|object| refers(context, field, object) == Some(true))
}

/// `call` is `remove()` or `set(null)`.
fn clear_shape(context: &Context, call: Node) -> bool {
    let name = call
        .child_by_field_name("name")
        .map(|name| context.text(name))
        .unwrap_or_default();
    match (name, arguments_of(call).as_slice()) {
        ("remove", []) => true,
        ("set", [value]) => value.kind() == "null_literal",
        _ => false,
    }
}

/// `call` clears another final field of the class that holds a JDK `ThreadLocal`, so it cannot throw.
fn clears_sibling(context: &Context, field: &Field, call: Node) -> bool {
    let Some(object) = call
        .child_by_field_name("object")
        .filter(|_| clear_shape(context, call))
    else {
        return false;
    };
    let name = match object.kind() {
        "identifier" => Some(object),
        "field_access" => object.child_by_field_name("field"),
        _ => None,
    };
    let Some(text) = name.map(|name| context.text(name)) else {
        return false;
    };
    let members = field
        .class
        .child_by_field_name("body")
        .map(named_children)
        .unwrap_or_default();
    let finals = members
        .into_iter()
        .filter(|member| member.kind() == "field_declaration" && has_modifier(*member, "final"));
    finals
        .flat_map(named_children)
        .filter(|part| part.kind() == "variable_declarator")
        .any(|declarator| {
            let Some(declared) = declarator
                .child_by_field_name("name")
                .filter(|declared| context.text(*declared) == text)
            else {
                return false;
            };
            let sibling = Field {
                class: field.class,
                name: field.name,
                text,
                declared: declared.id(),
            };
            jdk_thread_local(context, declarator) && refers(context, &sibling, object) == Some(true)
        })
}

/// The `finally` block clears the field in one of its own statements, preceded only by comments and clears that
/// cannot throw: any other statement may throw, exit or branch around the clear.
fn finally_clears(context: &Context, field: &Field, finally: Node) -> bool {
    let block = named_children(finally).into_iter().find(|part| part.kind() == "block");
    for statement in block.map(named_children).unwrap_or_default() {
        if statement.kind().ends_with("comment") {
            continue;
        }
        let call = statement
            .named_child(0)
            .filter(|call| statement.kind() == "expression_statement" && call.kind() == "method_invocation");
        match call {
            Some(call) if clears(context, field, call) => return true,
            Some(call) if clears_sibling(context, field, call) => {}
            _ => return false,
        }
    }
    false
}

/// A `try` around `set`, in the same method, whose `finally` clears the field.
fn paired(context: &Context, field: &Field, set: Node) -> bool {
    let mut inner = set;
    let mut current = parent(set);
    while let Some(above) = current {
        match above.kind() {
            "lambda_expression" | "class_body" | "enum_body" | "method_declaration" | "constructor_declaration" => {
                return false;
            }
            "try_statement" | "try_with_resources_statement"
                if above
                    .child_by_field_name("body")
                    .is_some_and(|body| body.id() == inner.id()) =>
            {
                let finally = named_children(above)
                    .into_iter()
                    .find(|part| part.kind() == "finally_clause");
                if finally.is_some_and(|finally| finally_clears(context, field, finally)) {
                    return true;
                }
            }
            _ => {}
        }
        inner = above;
        current = parent(above);
    }
    false
}

fn cleared_after_every_set(context: &Context, field: &Field) -> bool {
    let (mut sets, mut safe) = (0, true);
    walk(below_root(field.class, "program"), |node| {
        if !safe || !matches!(node.kind(), "identifier" | "field_access") {
            return;
        }
        match refers(context, field, node) {
            Some(false) => {}
            None => safe = false,
            Some(true) => {
                let call = parent(node).filter(|up| {
                    up.kind() == "method_invocation"
                        && up
                            .child_by_field_name("object")
                            .is_some_and(|object| object.id() == node.id())
                });
                let name = call
                    .and_then(|call| call.child_by_field_name("name"))
                    .map(|name| context.text(name))
                    .unwrap_or_default();
                match (name, call) {
                    ("get", _) => {}
                    (_, Some(call)) if clears(context, field, call) => {}
                    ("set", Some(call)) => {
                        sets += 1;
                        safe = paired(context, field, call);
                    }
                    _ => safe = false,
                }
            }
        }
    });
    safe && sets > 0
}
