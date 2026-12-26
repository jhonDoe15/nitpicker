//! DoNotCall.
use super::Context;
use super::fix_helpers::add_modifiers;
use super::fixes::Fix;
use super::hierarchy::{closure, declared_method, super_methods};
use super::keep::annotations;
use super::nodes::{name_position, position};
use super::vars::{Named, named};
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::request::cache::Kept;
use crate::engine::request::cache::for_request;
use crate::engine::source::{children, named_children, parent, walk};
use crate::java::helpers::has_modifier;
use crate::java::types::expr::Call;
use crate::java::types::model::{ClassInfo, Method, Type, flag};
use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt::Write as _;
use tree_sitter::Node;

const DO_NOT_CALL: &str = "com.google.errorprone.annotations.DoNotCall";

fn annotated(method: &Method) -> bool {
    method.detail.annotations.iter().any(|name| name == DO_NOT_CALL)
}

/// Whether a method that is not abstract could be overridden: not static, private, final or a constructor, in a class
/// that is not final or anonymous.
fn can_be_overridden(context: &Context, node: Node, info: &ClassInfo, method: &Method) -> bool {
    if has_modifier(node, "abstract") || method.is_abstract {
        return true;
    }
    if method.is_static || method.is_private || has_modifier(node, "final") || method.name == "<init>" {
        return false;
    }
    let constants_with_bodies = info.enum_constants.is_some() && has_constant_body(context, node);
    let final_class =
        info.flags & (flag::FINAL | flag::RECORD) != 0 || (info.enum_constants.is_some() && !constants_with_bodies);
    !final_class
        && !info
            .name
            .rsplit('.')
            .next()
            .is_some_and(|last| last.starts_with(|first: char| first.is_ascii_digit()))
}

fn has_constant_body(_context: &Context, method: Node) -> bool {
    let mut current = parent(method);
    while let Some(above) = current {
        if above.kind() == "enum_declaration" {
            let mut found = false;
            walk(above, |part| {
                found |=
                    part.kind() == "enum_constant" && children(part).iter().any(|inner| inner.kind() == "class_body");
            });
            return found;
        }
        current = parent(above);
    }
    false
}

thread_local! {
    static INHERITS: RefCell<Kept<HashMap<String, bool>>> = const { RefCell::new(Kept::new()) };
}

/// Whether a class or one of its supertypes declares a method annotated `@DoNotCall`.
fn inherits_annotated(context: &Context, class: &str) -> bool {
    if let Some(known) = INHERITS.with(|cache| for_request(cache, context.project.run).get(class).copied()) {
        return known;
    }
    let index = context.resolver.index;
    let found = index.get(class).is_some_and(|info| info.methods.iter().any(annotated))
        || closure(index, class)
            .iter()
            .any(|parent| index.get(parent).is_some_and(|info| info.methods.iter().any(annotated)));
    INHERITS.with(|cache| for_request(cache, context.project.run).insert(class.to_string(), found));
    found
}

pub fn do_not_call_method(context: &Context, node: Node) {
    if node.tag() != "method_declaration" {
        return;
    }
    let Some(owner) = crate::java::types::scope::enclosing_type(context.file, context.resolver.scope, node) else {
        return;
    };
    if !has_modifier_annotation(context, node) && !inherits_annotated(context, &owner) {
        return;
    }
    let Some((info, method)) = declared_method(context, node) else {
        return;
    };
    let at = name_position(node);
    if annotations(context, node).iter().any(|name| name == DO_NOT_CALL) {
        if has_modifier(node, "private") {
            context.report_fixed(
                "DoNotCall",
                node,
                at,
                "A private method that should not be called should simply be removed.",
                &[],
            );
            return;
        }
        if has_modifier(node, "abstract") || method.is_abstract || !can_be_overridden(context, node, info, method) {
            return;
        }
        let fix = add_modifiers(Fix::new(), node, &["final"]);
        context.report_fixed(
            "DoNotCall",
            node,
            at,
            "Methods annotated with @DoNotCall should be final or static.",
            &[fix],
        );
        return;
    }
    let found = super_methods(context.resolver.index, info, method)
        .into_iter()
        .find(|(_, other)| annotated(other));
    if let Some((owner, other)) = found {
        let message = format!(
            "Method overrides {} in {} which is annotated @DoNotCall, it should also be annotated.",
            other.name,
            super::hierarchy::simple_name(&owner.name)
        );
        let fix = Fix::new().insert(node.start_byte(), "@DoNotCall ").with_imports();
        context.report_fixed("DoNotCall", node, at, &message, &[fix]);
    }
}

fn has_modifier_annotation(context: &Context, node: Node) -> bool {
    crate::java::helpers::modifiers(node).is_some_and(|modifiers| {
        children(modifiers)
            .iter()
            .any(|part| part.kind().ends_with("annotation") && context.text(*part).contains("DoNotCall"))
    })
}

pub(super) fn owner_type(call: Node, resolved: &Call) -> String {
    let object = if call.kind() == "method_reference" {
        call.child(0)
    } else {
        call.child_by_field_name("object")
    };
    match object {
        Some(object) if object.kind() != "super" => resolved.receiver.name(),
        _ => resolved.declaring.clone(),
    }
}

const EXACT_GET_CLASS: &[(&str, &str)] = &[
    (
        "java.lang.StackTraceElement",
        "Calling getClass on StackTraceElement returns the Class object for StackTraceElement, you probably meant to retrieve the class containing the execution point represented by this stack trace element using getClassName",
    ),
    (
        "java.lang.StackWalker",
        "Calling getClass on StackWalker returns the Class object for StackWalker, you probably meant to retrieve the class containing the execution point represented by this StackWalker using getCallerClass",
    ),
    (
        "java.lang.reflect.Constructor",
        "Calling getClass on Constructor returns the Class object for Constructor, you probably meant to retrieve the class containing the constructor represented by this Constructor using getDeclaringClass",
    ),
    (
        "java.lang.reflect.Field",
        "Calling getClass on Field returns the Class object for Field, you probably meant to retrieve the class containing the field represented by this Field using getDeclaringClass",
    ),
    (
        "java.lang.reflect.Method",
        "Calling getClass on Method returns the Class object for Method, you probably meant to retrieve the class containing the method represented by this Method using getDeclaringClass",
    ),
    (
        "java.lang.reflect.ParameterizedType",
        "Calling getClass on ParameterizedType returns the Class object for ParameterizedType, you probably meant to retrieve the class containing the method represented by this ParameterizedType using getRawType",
    ),
    (
        "java.beans.BeanDescriptor",
        "Calling getClass on BeanDescriptor returns the Class object for BeanDescriptor, you probably meant to retrieve the class described by this BeanDescriptor using getBeanClass",
    ),
];

fn names(call: &Call) -> Vec<String> {
    call.method
        .parameters
        .iter()
        .map(super::super::types::model::Type::name)
        .collect()
}

/// Methods that never work on a class.
struct Unsupported {
    is_static: bool,
    class: &'static str,
    methods: &'static [&'static str],
    /// None for any parameters.
    parameters: Option<&'static [&'static str]>,
    message: &'static str,
}

/// The names of methods checked by more than a row of the table.
const OTHER_CHECKED: [&str; 8] = [
    "isEqualTo",
    "isNotEqualTo",
    "putFirst",
    "putLast",
    "addFirst",
    "addLast",
    "getClass",
    "run",
];

const UNSUPPORTED: [Unsupported; 9] = [
    Unsupported {
        is_static: true,
        class: "org.junit.Assert",
        methods: &["assertEquals"],
        parameters: Some(&["double", "double"]),
        message: "This method always throws java.lang.AssertionError. Use assertEquals(expected, actual, delta) to compare floating-point numbers",
    },
    Unsupported {
        is_static: true,
        class: "org.junit.Assert",
        methods: &["assertEquals"],
        parameters: Some(&["java.lang.String", "double", "double"]),
        message: "This method always throws java.lang.AssertionError. Use assertEquals(String, expected, actual, delta) to compare floating-point numbers",
    },
    Unsupported {
        is_static: false,
        class: "java.lang.Thread",
        methods: &["stop"],
        parameters: Some(&["java.lang.Throwable"]),
        message: "Thread.stop(Throwable) always throws an UnsupportedOperationException",
    },
    Unsupported {
        is_static: false,
        class: "java.sql.Date",
        methods: &[
            "getHours",
            "getMinutes",
            "getSeconds",
            "setHours",
            "setMinutes",
            "setSeconds",
        ],
        parameters: None,
        message: "The hour/minute/second getters and setters on java.sql.Date are guaranteed to throw IllegalArgumentException because java.sql.Date does not have a time component.",
    },
    Unsupported {
        is_static: false,
        class: "java.sql.Date",
        methods: &["toInstant"],
        parameters: None,
        message: "sqlDate.toInstant() is not supported. Did you mean to call toLocalDate() instead?",
    },
    Unsupported {
        is_static: false,
        class: "java.sql.Time",
        methods: &[
            "getYear", "getMonth", "getDay", "getDate", "setYear", "setMonth", "setDate",
        ],
        parameters: None,
        message: "The year/month/day getters and setters on java.sql.Time are guaranteed to throw IllegalArgumentException because java.sql.Time does not have a date component.",
    },
    Unsupported {
        is_static: false,
        class: "java.sql.Time",
        methods: &["toInstant"],
        parameters: None,
        message: "sqlTime.toInstant() is not supported. Did you mean to call toLocalTime() instead?",
    },
    Unsupported {
        is_static: false,
        class: "java.util.concurrent.ThreadLocalRandom",
        methods: &["setSeed"],
        parameters: None,
        message: "ThreadLocalRandom does not support setting a seed.",
    },
    Unsupported {
        is_static: false,
        class: "java.util.concurrent.locks.ReentrantReadWriteLock.ReadLock",
        methods: &["newCondition"],
        parameters: None,
        message: "ReadLocks do not support conditions.",
    },
];

/// The explanation Error Prone lists for a method it cannot annotate, in the order of its table.
fn third_party(context: &Context, node: Node, call: &Call) -> Option<&'static str> {
    let name = call.method.name.as_str();
    let is_checked = OTHER_CHECKED.contains(&name) || UNSUPPORTED.iter().any(|row| row.methods.contains(&name));
    if !is_checked {
        return None;
    }
    let owner = owner_type(node, call);
    let params = names(call);
    let is_static = call.method.is_static;
    let unsupported = UNSUPPORTED.iter().find(|row| {
        row.is_static == is_static
            && row.class == owner
            && row.methods.contains(&name)
            && row.parameters.is_none_or(|parameters| params == parameters)
    });
    if let Some(row) = unsupported {
        return Some(row.message);
    }
    if is_static {
        return None;
    }
    let under = |class: &str| context.resolver.index.is_subtype(&owner, class);
    match name {
        "isEqualTo" | "isNotEqualTo" => compares_builder(node, &owner, &params),
        "putFirst" | "putLast" if under("java.util.SortedMap") => Some(SORTED),
        "addFirst" | "addLast" if under("java.util.SortedSet") => Some(SORTED),
        "getClass" => {
            let exact = EXACT_GET_CLASS.iter().find(|(class, _)| *class == owner);
            let inherited = || INHERITED_GET_CLASS.iter().find(|(class, _)| under(class));
            exact.or_else(inherited).map(|(_, message)| *message)
        }
        "run" if params.is_empty() && under("java.lang.Thread") => {
            let is_super = node
                .child_by_field_name("object")
                .is_some_and(|object| object.kind() == "super");
            (node.kind() != "method_invocation" || !is_super).then_some(
                "Calling run on Thread runs work on this thread, rather than the given thread, you probably meant to call start",
            )
        }
        _ => None,
    }
}

const SORTED: &str = "Sorted collections do not support insertions with explicit positioning";

/// The classes whose subclasses count as well.
const INHERITED_GET_CLASS: [(&str, &str); 2] = [
    (
        "java.lang.management.LockInfo",
        "Calling getClass on LockInfo returns the Class object for LockInfo, you probably meant to retrieve the class of the object that is being locked using getClassName",
    ),
    (
        "com.google.common.reflect.TypeToken",
        "Calling getClass on TypeToken returns the Class object for TypeToken, you probably meant to retrieve the class described by this TypeToken using getRawType",
    ),
];

/// A protocol buffer message compared with a builder that is not `null`.
fn compares_builder(node: Node, owner: &str, params: &[String]) -> Option<&'static str> {
    let is_builder = owner == "com.google.common.truth.extensions.proto.LiteProtoSubject"
        && params == ["com.google.protobuf.MessageLite.Builder"];
    let given = node.child_by_field_name("arguments").map_or_default(named_children);
    let argument = given.into_iter().find(|part| !part.kind().ends_with("comment"))?;
    (is_builder && argument.kind() != "null_literal").then_some(
        "A Builder can never compare equal to a MessageLite instance. Use `build()`, or `buildPartial()` on the argument to get a `MessageLite` for comparison instead. Or, if you are passing `null`, use `isNull()`.",
    )
}

/// The text of the string given to `@DoNotCall`, read from the declaration when this file has it.
fn value_of(context: &Context, call: &Call) -> String {
    let mut found = String::new();
    walk(context.file.tree.root_node(), |node| {
        if node.kind() != "method_declaration" || !found.is_empty() {
            return;
        }
        let Some((info, method)) = declared_method(context, node) else {
            return;
        };
        if info.name != call.declaring || method.parameters != call.method.parameters || method.name != call.method.name
        {
            return;
        }
        for annotation in crate::java::helpers::modifiers(node).map_or_default(children) {
            if annotation.kind() != "annotation"
                || annotation
                    .child_by_field_name("name")
                    .is_none_or(|name| !context.text(name).ends_with("DoNotCall"))
            {
                continue;
            }
            walk(annotation, |part| {
                if part.kind() == "string_literal" && found.is_empty() {
                    found = crate::java::types::expr::literal_text(context.file, part).unwrap_or_default();
                }
            });
        }
    });
    found
}

fn symbol_text(call: &Call) -> String {
    let generics = if call.method.type_parameters.is_empty() {
        String::new()
    } else {
        format!("<{}>", call.method.type_parameters.join(","))
    };
    format!("{generics}{}({})", call.method.name, call.method.shown)
}

fn describe(context: &Context, node: Node, call: &Call, at: usize) {
    let value = value_of(context, call);
    let mut message = format!("{}.{} should not be called", call.declaring, symbol_text(call));
    if value.is_empty() {
        message.push_str(", see its documentation for details.");
    } else {
        let _ = write!(message, ": {value}");
    }
    context.report_fixed("DoNotCall", node, at, &message, &[]);
}

/// Whether a variable is final, or never given a value again.
pub(super) fn considered_final(context: &Context, declarator: Node) -> bool {
    let Some(declaration) = parent(declarator) else {
        return false;
    };
    if has_modifier(declaration, "final") {
        return true;
    }
    if declaration.kind() != "local_variable_declaration" {
        return false;
    }
    let Some(name) = declarator.child_by_field_name("name").map(|name| context.text(name)) else {
        return false;
    };
    let Some(scope) = parent(declaration) else { return false };
    let mut assigned = false;
    walk(scope, |part| {
        let target = match part.kind() {
            "assignment_expression" => part.child_by_field_name("left"),
            "update_expression" => part.named_child(0),
            _ => None,
        };
        assigned |= target.is_some_and(|target| target.kind() == "identifier" && context.text(target) == name);
    });
    !assigned
}

/// Uses of a variable that is never given another value and holds an object of a class with an annotated method.
fn through_declaration(context: &Context, declarator: Node) {
    let (Some(value), Some(name)) = (
        declarator.child_by_field_name("value"),
        declarator.child_by_field_name("name"),
    ) else {
        return;
    };
    let Some(scope) = parent(declarator)
        .filter(|holder| matches!(holder.kind(), "local_variable_declaration" | "field_declaration"))
        .and_then(parent)
    else {
        return;
    };
    let Some(Type::Class(seen, _)) = context.resolver.type_of(value) else {
        return;
    };
    if !inherits_annotated(context, &seen) || !considered_final(context, declarator) {
        return;
    }
    let index = context.resolver.index;
    let name = context.text(name);
    walk(scope, |node| {
        if node.kind() != "method_invocation" {
            return;
        }
        let Some(object) = node
            .child_by_field_name("object")
            .filter(|object| object.kind() == "identifier" && context.text(*object) == name)
        else {
            return;
        };
        if !matches!(named(context, object), Some(Named::Variable(found)) if found.id() == declarator.id()) {
            return;
        }
        let Some(call) = context.resolver.resolve_call(node) else {
            return;
        };
        if call.method.is_static || annotated(&call.method) {
            return;
        }
        let mut classes = vec![seen.clone()];
        classes.extend(closure(index, &seen));
        for class in classes {
            let Some(info) = index.get(&class) else { continue };
            let found = info.methods.iter().find(|method| {
                method.name == call.method.name
                    && method.parameters == call.method.parameters
                    && !method.is_static
                    && annotated(method)
            });
            if let Some(method) = found {
                let through = Call {
                    raw: false,
                    receiver: call.receiver.clone(),
                    declaring: info.name.clone(),
                    method: method.clone(),
                };
                describe(context, node, &through, position(node));
                return;
            }
        }
    });
}

/// The method a method reference names: javac's choice for the function it implements, or without a known function,
/// the method that is the same for every arity that fits.
fn reference_call(context: &Context, node: Node) -> Option<Call> {
    if let Some(taken) = super::reference_choice::taken(context, node) {
        return super::reference_choice::chosen(context, node, &taken);
    }
    let mut found: Option<Call> = None;
    for count in 0..4 {
        let taken = vec![Type::Variable("T".to_string()); count];
        let Some((owner, info, method, _)) = context.resolver.reference_method(node, &taken) else {
            continue;
        };
        let call = Call {
            raw: false,
            receiver: owner,
            declaring: info.name.clone(),
            method: method.clone(),
        };
        match &found {
            Some(first) if first.method.parameters != call.method.parameters || first.declaring != call.declaring => {
                return None;
            }
            Some(_) => {}
            None => found = Some(call),
        }
    }
    found
}

pub fn do_not_call_use(context: &Context, node: Node) {
    if node.tag() == "variable_declarator" {
        through_declaration(context, node);
        return;
    }
    let call = match node.tag() {
        "method_invocation" => context.resolver.resolve_call(node),
        "method_reference" => reference_call(context, node),
        _ => None,
    };
    let Some(call) = call else { return };
    let at = if node.kind() == "method_invocation" {
        position(node)
    } else {
        node.start_byte()
    };
    if let Some(message) = third_party(context, node, &call) {
        context.report_fixed("DoNotCall", node, at, message, &[]);
        return;
    }
    if call.method.detail.annotations.iter().any(|name| name == DO_NOT_CALL) {
        describe(context, node, &call, at);
    }
}
