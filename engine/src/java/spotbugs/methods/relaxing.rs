//! NP_METHOD_PARAMETER_TIGHTENS_ANNOTATION and NP_METHOD_RETURN_RELAXING_ANNOTATION: a method that marks a
//! parameter stricter, or its result looser, than a method it overrides marks them.
//!
//! As measured on SpotBugs 4.9.8:
//! - Marks are read by name: `@CheckForNull` (any package) and the `@Nullable` of
//!   AndroidX, the Android support library, the Checker Framework, JetBrains and Eclipse say "check for null";
//!   `@Nonnull` or `@NonNull` (any package, whatever `when` says) and JetBrains' `@NotNull` say "never null";
//!   any other `@Nullable` says "may be null", SpotBugs' `@UnknownNullness` says "unknown". Nicknames and defaults
//!   do not count. On the overriding method only declaration marks count, not type-use ones. Where several are
//!   written, the method above takes the last; a parameter below takes the last that is not "check for null"
//!   (that one only when alone), and a result below that carries any "check for null" or "may be null" mark has it.
//! - `Object.equals` takes null; `Object.toString`, `Object.clone` and `CharSequence.toString` never return it.
//! - A parameter "check for null" above and "never null" below is high priority; "may be null" or "unknown"
//!   below is medium. A result "never null" above and "check for null" or "may be null" below is high priority.
//! - The methods above are those of the superclasses and of the interfaces the class itself implements (not those
//!   of a superclass) with the same name and number of parameters, each parameter the same or a supertype of the
//!   one below; private ones count, static ones do not. A constructor is compared with those of its superclasses.
//! - The line is the first line of the method's code (the closing brace of an empty body), none without a body.
//!   A bridge method javac writes is checked as well, on the class's first line, with the marks of the method it
//!   calls. The parameter is named by its local variable slot as if every parameter took one, `$L` and the slot
//!   when that slot holds no parameter or the method has no code; the SARIF place then names it `?`.
use super::super::{Context, names, place};
use super::marked_params::first_line;
use crate::engine::source::{children, parent};
use crate::java::helpers::has_modifier;
use crate::java::types::index::TypeIndex;
use crate::java::types::model::{ClassInfo, Method, Type, target};
use tree_sitter::Node;

pub const TIGHTENS: &str = "NP_METHOD_PARAMETER_TIGHTENS_ANNOTATION";
pub const RELAXING: &str = "NP_METHOD_RETURN_RELAXING_ANNOTATION";

#[derive(Clone, Copy, PartialEq)]
enum Mark {
    CheckForNull,
    Nullable,
    Unknown,
    Nonnull,
}

const CHECK_FOR_NULL: &[&str] = &[
    "androidx.annotation.Nullable",
    "android.support.annotation.Nullable",
    "org.checkerframework.checker.nullness.qual.Nullable",
    "org.jetbrains.annotations.Nullable",
    "org.eclipse.jdt.annotation.Nullable",
];

/// Packages whose nullness annotations are type-use only: not read on the overriding method.
const TYPE_USE: &[&str] = &[
    "org.jspecify.annotations.",
    "org.checkerframework.checker.nullness.qual.",
    "org.eclipse.jdt.annotation.",
];

fn mark_of(name: &str) -> Option<Mark> {
    let simple = name.rsplit('.').next().unwrap_or(name);
    if simple == "CheckForNull" || CHECK_FOR_NULL.contains(&name) {
        Some(Mark::CheckForNull)
    } else if simple == "Nonnull" || simple == "NonNull" || name == "org.jetbrains.annotations.NotNull" {
        Some(Mark::Nonnull)
    } else if name == "edu.umd.cs.findbugs.annotations.UnknownNullness" {
        Some(Mark::Unknown)
    } else if simple == "Nullable" {
        Some(Mark::Nullable)
    } else {
        None
    }
}

fn type_use_only(index: &TypeIndex, name: &str) -> bool {
    let declared = || index.get_seen(name).and_then(|class| class.targets);
    let places = target::bit("PARAMETER") | target::bit("METHOD");
    TYPE_USE.iter().any(|prefix| name.starts_with(prefix))
        || declared().is_some_and(|bits| bits & target::bit("TYPE_USE") != 0 && bits & places == 0)
}

/// The mark of one parameter or result of a method above: the last annotation that is one.
fn mark(index: &TypeIndex, written: &[String]) -> Option<Mark> {
    marks(index, written, false).last().copied()
}

fn marks(index: &TypeIndex, written: &[String], below: bool) -> Vec<Mark> {
    written
        .iter()
        .filter(|name| !below || !type_use_only(index, name))
        .filter_map(|name| mark_of(name))
        .collect()
}

/// The mark of a parameter of the overriding method: the last one that is not "check for null", that one only
/// when it is the only kind written.
fn parameter_mark(index: &TypeIndex, written: &[String]) -> Option<Mark> {
    let found = marks(index, written, true);
    found
        .iter()
        .rev()
        .find(|mark| **mark != Mark::CheckForNull)
        .or(found.last())
        .copied()
}

/// Whether the result of the overriding method may be null: any "check for null" or "may be null" mark written.
fn result_loose(index: &TypeIndex, written: &[String]) -> bool {
    marks(index, written, true)
        .iter()
        .any(|mark| matches!(mark, Mark::CheckForNull | Mark::Nullable))
}

fn object_parameter(parameters: &[Type]) -> bool {
    matches!(parameters, [Type::Class(name, _)] if name == "java.lang.Object")
}

/// The marks SpotBugs knows on JDK methods every class overrides: `Object.equals` takes null, `Object.toString`,
/// `Object.clone` and `CharSequence.toString` never return it.
fn jdk_parameter_loose(index: &TypeIndex, own: &str, checked: &Checked) -> bool {
    checked.name == "equals" && object_parameter(checked.parameters) && !interface(index, own)
}

fn jdk_result_nonnull(index: &TypeIndex, own: &str, checked: &Checked) -> bool {
    checked.parameters.is_empty()
        && (checked.name == "toString" || checked.name == "clone")
        && (!interface(index, own) || index.is_subtype_seen(own, "java.lang.CharSequence"))
}

fn interface(index: &TypeIndex, own: &str) -> bool {
    index.get_seen(own).is_some_and(|class| class.is_interface)
}

/// The classes and interfaces whose methods SpotBugs compares with those of `own`: its superclasses, and the
/// interfaces it implements itself, with theirs.
fn above(index: &TypeIndex, own: &str) -> Vec<String> {
    let mut found = Vec::new();
    let Some(class) = index.get_seen(own) else { return found };
    let mut superclass = class.superclass.clone();
    while let Some(name) = superclass.filter(|name| !found.contains(name)) {
        superclass = index.get_seen(&name).and_then(|info| info.superclass.clone());
        found.push(name);
    }
    let mut pending: Vec<String> = class.interfaces.clone();
    while let Some(name) = pending.pop() {
        if found.contains(&name) {
            continue;
        }
        pending.extend(
            index
                .get_seen(&name)
                .map(|info| info.interfaces.clone())
                .unwrap_or_default(),
        );
        found.push(name);
    }
    found
}

fn takes(index: &TypeIndex, below: &Type, above: &Type) -> bool {
    let (below, above) = (below.erased(), above.erased());
    below == above
        || matches!((&below, &above), (Type::Class(name, _), Type::Class(other, _)) if index.is_subtype_seen(name, other))
}

/// A method as SpotBugs checks it: the one written, or a bridge javac writes for it.
struct Checked<'m> {
    name: &'m str,
    parameters: &'m [Type],
    method: &'m Method,
}

fn compared<'i>(index: &'i TypeIndex, own: &str, checked: &Checked) -> Vec<&'i Method> {
    let constructor = checked.name == "<init>";
    let classes = above(index, own);
    let wanted = |class: &&ClassInfo| !constructor || !class.is_interface;
    classes
        .iter()
        .filter_map(|name| index.get_seen(name))
        .filter(wanted)
        .flat_map(|class| &class.methods)
        .filter(|other| {
            other.name == checked.name
                && !other.is_static
                && other.parameters.len() == checked.parameters.len()
                && checked
                    .parameters
                    .iter()
                    .zip(&other.parameters)
                    .all(|(below, above)| takes(index, below, above))
        })
        .collect()
}

/// The positions of the parameters that tighten a mark, with the priority, and whether the result relaxes one.
fn verdict(index: &TypeIndex, own: &str, checked: &Checked) -> (Vec<(usize, u8)>, bool) {
    let others = compared(index, own, checked);
    let method = checked.method;
    let mut tightened = Vec::new();
    for position in 0..checked.parameters.len() {
        let below = method
            .detail
            .parameter_annotations
            .get(position)
            .and_then(|written| parameter_mark(index, written));
        let priority = match below {
            Some(Mark::Nonnull) => 1,
            Some(Mark::Nullable | Mark::Unknown) => 2,
            _ => continue,
        };
        let loose = |other: &&Method| {
            other
                .detail
                .parameter_annotations
                .get(position)
                .and_then(|written| mark(index, written))
                == Some(Mark::CheckForNull)
        };
        if others.iter().any(loose) || (position == 0 && jdk_parameter_loose(index, own, checked)) {
            tightened.push((position, priority));
        }
    }
    let relaxes = result_loose(index, &method.detail.annotations)
        && (jdk_result_nonnull(index, own, checked)
            || others.iter().any(|other| {
                let mut written = other.detail.annotations.clone();
                written.extend(other.detail.result_marks.iter().cloned());
                mark(index, &written) == Some(Mark::Nonnull)
            }));
    (tightened, relaxes)
}

/// The slot javac gives the parameter at `position` were every parameter one slot wide, and the name of the
/// parameter that really sits there, if any.
fn slot_name(context: &Context, declaration: Node, parameters: &[Type], position: usize) -> String {
    let register = position + 1;
    if declaration.child_by_field_name("body").is_none() {
        return format!("$L{register}");
    }
    let mut slot = 1;
    let listed = declaration
        .child_by_field_name("parameters")
        .map(children)
        .unwrap_or_default();
    let formal = listed
        .into_iter()
        .filter(|part| matches!(part.kind(), "formal_parameter" | "spread_parameter"));
    for (parameter, kind) in formal.zip(parameters) {
        if slot == register {
            let name = parameter.child_by_field_name("name").or_else(|| {
                children(parameter)
                    .into_iter()
                    .find(|part| part.kind() == "variable_declarator")
                    .and_then(|part| part.child_by_field_name("name"))
            });
            if let Some(name) = name {
                return context.text(name).to_string();
            }
        }
        slot += if matches!(kind, Type::Primitive(name) if *name == "long" || *name == "double") {
            2
        } else {
            1
        };
    }
    format!("$L{register}")
}

fn report(
    context: &Context,
    at: Node,
    line: usize,
    label: &str,
    names: &dyn Fn(usize) -> String,
    (tightened, relaxes): (Vec<(usize, u8)>, bool),
) {
    for (position, priority) in tightened {
        let name = names(position);
        let message =
            format!("Method {label} overrides the nullness annotation of parameter {name} in an incompatible way");
        let place = place::variable(label, if name.starts_with("$L") { "?" } else { &name });
        context.report_listed(
            TIGHTENS,
            at,
            line,
            message,
            place,
            priority,
            vec![label.to_string(), name],
        );
    }
    if relaxes {
        let message = format!("Method {label} overrides the return value nullness annotation in an incompatible way.");
        context.report_listed(
            RELAXING,
            at,
            line,
            message,
            place::function(label),
            1,
            vec![label.to_string()],
        );
    }
}

/// Whether javac gives a class's constructors the parameters as written: not an inner, local or anonymous class,
/// an enum or a record.
fn plain_constructors(class: Node) -> bool {
    match class.kind() {
        "class_declaration" => {
            has_modifier(class, "static")
                || parent(class).is_some_and(|above| above.kind() == "program")
                || parent(class).and_then(parent).is_some_and(|holder| {
                    matches!(holder.kind(), "interface_declaration" | "annotation_type_declaration")
                })
        }
        _ => false,
    }
}

/// The line SpotBugs gives a method: the first line of its code, the closing brace of an empty body, the line of
/// the name of a constructor that only calls `super()`; none without a body.
fn method_line(context: &Context, declaration: Node) -> usize {
    let Some(body) = declaration.child_by_field_name("body") else {
        return 0;
    };
    match first_line(declaration, body) {
        Some(first) => context.line(first),
        None if declaration.kind() == "constructor_declaration" => declaration
            .child_by_field_name("name")
            .map_or(0, |name| context.line(name)),
        None => context.line_at(body.end_byte().saturating_sub(1)),
    }
}

fn members(class: Node) -> Vec<Node> {
    let body = class
        .child_by_field_name("body")
        .or_else(|| children(class).into_iter().find(|part| part.kind() == "class_body"));
    let mut found = Vec::new();
    for member in body.map(children).unwrap_or_default() {
        if member.kind() == "enum_body_declarations" {
            found.extend(children(member));
        } else {
            found.push(member);
        }
    }
    found
        .into_iter()
        .filter(|member| matches!(member.kind(), "method_declaration" | "constructor_declaration"))
        .collect()
}

pub fn check<'a>(context: &Context<'a>, class: Node<'a>) {
    if !context.wants(&[TIGHTENS, RELAXING]) {
        return;
    }
    let Some(own) = context.resolver.scope.names.get(&class.id()) else {
        return;
    };
    let index = context.resolver.index;
    let Some(info) = index.get(own) else { return };
    let class_line = context.line(class);
    for declaration in members(class) {
        let constructor = declaration.kind() == "constructor_declaration";
        if has_modifier(declaration, "static") || (constructor && !plain_constructors(class)) {
            continue;
        }
        let name = if constructor {
            "<init>"
        } else {
            declaration
                .child_by_field_name("name")
                .map_or("", |name| context.text(name))
        };
        let erased = context
            .resolver
            .parameters(declaration.child_by_field_name("parameters"))
            .0;
        let Some(method) = info
            .methods
            .iter()
            .find(|method| method.name == name && method.parameters == erased && !method.is_static)
        else {
            continue;
        };
        let label = names::method(context, own, declaration, None);
        let written = Checked {
            name,
            parameters: &method.parameters,
            method,
        };
        let named = |position: usize| slot_name(context, declaration, &method.parameters, position);
        report(
            context,
            declaration,
            method_line(context, declaration),
            &label,
            &named,
            verdict(index, own, &written),
        );
        if constructor || method.is_private {
            continue;
        }
        for bridge in bridges(index, own, method) {
            let shown: Vec<String> = bridge.iter().map(|kind| names::simple(context, kind)).collect();
            let label = format!("{}.{name}({})", names::binary(context, own), shown.join(", "));
            let checked = Checked {
                name,
                parameters: &bridge,
                method,
            };
            let named = |position: usize| format!("$L{}", position + 1);
            report(
                context,
                class,
                class_line,
                &label,
                &named,
                verdict(index, own, &checked),
            );
        }
    }
}

fn variable_like(kind: &Type) -> bool {
    match kind {
        Type::Variable(_) => true,
        Type::Array(inner) => variable_like(inner),
        _ => false,
    }
}

/// The erased parameters of each bridge javac writes for a method: one per method it overrides whose erased
/// parameters or result differ from its own.
fn bridges(index: &TypeIndex, own: &str, method: &Method) -> Vec<Vec<Type>> {
    let mut found: Vec<(Vec<Type>, Type)> = Vec::new();
    for ancestor in index.lineage_seen(own).iter().skip(1) {
        let Some(info) = index.get_seen(ancestor) else { continue };
        for other in &info.methods {
            if other.name != method.name
                || other.is_static
                || other.is_private
                || other.parameters.len() != method.parameters.len()
            {
                continue;
            }
            let overrides = method
                .parameters
                .iter()
                .zip(&other.parameters)
                .zip(&other.generic_parameters)
                .all(|((own, erased), generic)| own.erased() == erased.erased() || variable_like(generic));
            let erased: Vec<Type> = other.parameters.iter().map(Type::erased).collect();
            let differs = erased != method.parameters.iter().map(Type::erased).collect::<Vec<_>>()
                || other.returns.erased() != method.returns.erased();
            let key = (erased, other.returns.erased());
            if overrides && differs && !found.contains(&key) {
                found.push(key);
            }
        }
    }
    found.into_iter().map(|(parameters, _)| parameters).collect()
}
