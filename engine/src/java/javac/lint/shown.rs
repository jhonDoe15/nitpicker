//! Names as javac's diagnostics print them: a class by its simple name, after the classes around it when it is an
//! inner class (`Box.Inner`); a method as `<T>name(Type,Type...)`; a constructor by its class's simple name, or as
//! `Box.Inner(..)` for an inner class.
use crate::java::types::index::TypeIndex;
use crate::java::types::model::{ClassInfo, Method, Type, flag, target};
use crate::java::types::project::jdk_major;

pub fn class_shown(index: &TypeIndex, class: &str) -> String {
    let simple = |name: &str| name.rsplit('.').next().unwrap_or(name).to_string();
    let mut shown = simple(class);
    let mut current = class;
    while let Some(around) = outer(index, current) {
        shown = format!("{}.{shown}", simple(around));
        current = around;
    }
    shown
}

/// The class around an inner class.
pub fn outer<'n>(index: &TypeIndex, name: &'n str) -> Option<&'n str> {
    name.rsplit_once('.')
        .map(|(outer, _)| outer)
        .filter(|_| inner(index, name))
}

/// Whether a class has an instance of the class around it: a member class that is not static, in a class.
fn inner(index: &TypeIndex, name: &str) -> bool {
    let Some(info) = index.get(name) else { return false };
    let around = name.rsplit_once('.').and_then(|(outer, _)| index.get(outer));
    !is_static(info) && info.outer_instance != Some(false) && around.is_some_and(|around| !around.is_interface)
}

fn is_static(info: &ClassInfo) -> bool {
    info.is_interface || info.flags & (flag::STATIC | flag::ENUM | flag::RECORD) != 0
}

/// Where javac says a class is: the class around a member class, else its package.
pub fn class_location(index: &TypeIndex, class: &str) -> String {
    let package = index.get(class).map(|info| info.package.clone()).unwrap_or_default();
    match class
        .rsplit_once('.')
        .map(|(around, _)| around)
        .filter(|around| *around != package && index.get(around).is_some())
    {
        Some(around) => class_shown(index, around),
        None if package.is_empty() => "unnamed package".to_string(),
        None => package,
    }
}

pub fn type_shown(index: &TypeIndex, kind: &Type) -> String {
    match kind {
        Type::Class(name, arguments) if arguments.is_empty() => class_shown(index, name),
        Type::Class(name, arguments) => {
            format!(
                "{}<{}>",
                class_shown(index, name),
                arguments
                    .iter()
                    .map(|argument| type_shown(index, argument))
                    .collect::<Vec<_>>()
                    .join(",")
            )
        }
        Type::Array(element) => format!("{}[]", type_shown(index, element)),
        Type::Variable(name) => name.clone(),
        Type::Wildcard => "?".to_string(),
        Type::Bounded(lower, bound) => format!(
            "? {} {}",
            if *lower { "super" } else { "extends" },
            type_shown(index, bound)
        ),
        Type::Primitive(name) => (*name).to_string(),
        Type::Null => "<nulltype>".to_string(),
    }
}

/// A method or constructor of `declaring`; `extra` type parameters come first, as for the constructor javac makes
/// up for a diamond.
/// Nothing when the parameter types as written are not known.
pub fn method_shown(index: &TypeIndex, declaring: &str, method: &Method, extra: &[String]) -> Option<String> {
    if method.shown.is_empty() && !method.parameters.is_empty() {
        return None;
    }
    let parameters: Vec<&String> = extra.iter().chain(&method.type_parameters).collect();
    let prefix = if parameters.is_empty() {
        String::new()
    } else {
        format!(
            "<{}>",
            parameters
                .iter()
                .map(|name| name.as_str())
                .collect::<Vec<_>>()
                .join(",")
        )
    };
    let name = match method.name.as_str() {
        "<init>" if inner(index, declaring) => class_shown(index, declaring),
        "<init>" => declaring.rsplit('.').next().unwrap_or(declaring).to_string(),
        _ => method.name.clone(),
    };
    Some(format!("{prefix}{name}({})", simple_names(index, &method.shown)))
}

/// Whether javac prints a parameter type of a method with annotations: those of a method of the sources, and from JDK
/// 22 on those in a class file.
pub fn annotated_parameters(index: &TypeIndex, declaring: &str, method: &Method) -> bool {
    if !index.from_source(declaring) {
        return method.detail.parameter_marks && jdk_major() >= 22;
    }
    let of_type = |name: &String| {
        index
            .get(name)
            .and_then(|info| info.targets)
            .is_some_and(|bits| bits & target::bit("TYPE_USE") != 0)
    };
    method.detail.parameter_marks || method.detail.parameter_annotations.iter().flatten().any(of_type)
}

/// The qualified names of a printed type list turned into the names javac prints.
fn simple_names(index: &TypeIndex, text: &str) -> String {
    let mut out = String::new();
    let mut run = String::new();
    let flush = |run: &mut String, out: &mut String| {
        let dots = run.len() - run.trim_end_matches('.').len();
        let name = &run[..run.len() - dots];
        if name.contains('.') && !name.starts_with('.') {
            out.push_str(&if index.get(name).is_some() {
                class_shown(index, name)
            } else {
                name.rsplit('.').next().unwrap_or(name).to_string()
            });
        } else {
            out.push_str(name);
        }
        out.push_str(&".".repeat(dots));
        run.clear();
    };
    for character in text.chars() {
        if character.is_alphanumeric() || matches!(character, '_' | '$' | '.') {
            run.push(character);
        } else {
            flush(&mut run, &mut out);
            out.push(character);
        }
    }
    flush(&mut run, &mut out);
    out
}
