//! Method references the compiler cannot hand to the runtime as they are and compiles as a lambda instead, and
//! lambdas that must be serializable. Both change how the lambdas of a class are numbered.
use crate::engine::source::{children, parent};
use crate::java::types::model::{Method, Type, flag};
use crate::java::types::scope::{Resolver, enclosing_types};
use tree_sitter::Node;

const SERIALIZABLE: &str = "java.io.Serializable";

pub fn is_local_class(class: &str) -> bool {
    class
        .split('.')
        .any(|part| part.starts_with(|first: char| first.is_ascii_digit()))
}

/// A member class that needs an instance of the class around it.
pub(crate) fn inner_class(resolver: &Resolver, class: &str) -> bool {
    let Some(info) = resolver.index.get(class) else {
        return false;
    };
    let Some((outer, _)) = class.rsplit_once('.') else {
        return false;
    };
    let nested = outer.len() > info.package.len();
    let own_static = info.is_interface || info.flags & (flag::STATIC | flag::ENUM | flag::RECORD) != 0;
    nested && !own_static && !resolver.index.get(outer).is_some_and(|around| around.is_interface)
}

/// The parameter types of the function a method reference stands for, when its target type is known.
fn taken(resolver: &Resolver, reference: Node) -> Option<Vec<Type>> {
    let target = resolver.type_of(reference)?;
    let (declaring, method) = resolver.index.functional_method(&target.name())?;
    let map = resolver.index.member_map(&target, &declaring.name);
    Some(
        method
            .generic_parameters
            .iter()
            .map(|kind| kind.substitute(&map))
            .collect(),
    )
}

/// A type that stands for several at once: `A & B`, or a type variable bound by more than one type.
fn several_bounds(resolver: &Resolver, at: Node, kind: &Type) -> bool {
    match kind {
        Type::Class(name, _) => name.contains('&'),
        Type::Variable(name) => crate::java::types::scope::type_parameter(resolver.file, at, name)
            .is_some_and(|declared| resolver.file.text_of(declared).contains('&')),
        _ => false,
    }
}

/// Whether the method reference is compiled as a lambda: a parameter of several types at once, `super::m` and
/// `Outer.super::m`, an array constructor or `clone()` of an array, the constructor of a local or inner class, a method
/// with a variable number of parameters that is not handed one array, or a protected method inherited from another
/// package.
pub fn becomes_lambda(resolver: &Resolver, reference: Node) -> bool {
    let parts = children(reference);
    let (Some(first), Some(last)) = (parts.first().copied(), parts.last().copied()) else {
        return false;
    };
    let file = resolver.file;
    let receiver_text: String = file.text_of(first).split_whitespace().collect();
    if receiver_text == "super" || receiver_text.ends_with(".super") || first.kind() == "array_type" {
        return true;
    }
    let on = Receiver::of(resolver, reference, first);
    if last.kind() == "new" {
        return on
            .class
            .is_some_and(|class| is_local_class(&class) || inner_class(resolver, &class));
    }
    let taken = taken(resolver, reference);
    let several = |kinds: &Vec<Type>| kinds.iter().any(|kind| several_bounds(resolver, reference, kind));
    if taken.as_ref().is_some_and(several) {
        return true;
    }
    let Some(receiver) = &on.kind else { return false };
    let name = file.text_of(last);
    if matches!(receiver, Type::Array(_)) {
        return name == "clone";
    }
    let candidates = resolver.index.methods(&receiver.name(), name);
    if candidates.is_empty() {
        return false;
    }
    let own_package = &resolver.scope.package;
    if candidates
        .iter()
        .all(|(declaring, method)| method.flags & flag::PROTECTED != 0 && &declaring.package != own_package)
    {
        return true;
    }
    let methods: Vec<&Method> = candidates.iter().map(|(_, method)| &**method).collect();
    needs_array(&methods, taken.as_deref(), on.is_bound)
}

/// What stands before the `::`.
struct Receiver {
    class: Option<String>,
    kind: Option<Type>,
    /// Whether it is a value, which no argument stands for.
    is_bound: bool,
}

impl Receiver {
    fn of(resolver: &Resolver, reference: Node, first: Node) -> Receiver {
        let file = resolver.file;
        let simple = if first.kind() == "generic_type" {
            first.named_child(0).unwrap_or(first)
        } else {
            first
        };
        let written: String = file.text_of(simple).split_whitespace().collect();
        let plain = written
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '$' | '.'));
        let qualified_this = first
            .child_by_field_name("field")
            .filter(|field| field.kind() == "this")
            .and_then(|_| first.child_by_field_name("object"));
        let named = plain && first.kind() != "this" && qualified_this.is_none();
        let class = named.then(|| resolver.class_name(reference, &written)).flatten();
        let variable = first.kind() == "identifier" && resolver.is_variable(first, &written);
        let around = || enclosing_types(resolver.scope, reference).into_iter().next();
        let kind = match (&class, first.kind()) {
            (Some(class), _) if !variable => Some(Type::class(class)),
            (_, "this") => around().map(|own| Type::class(&own)),
            _ => match qualified_this {
                Some(outer) => resolver
                    .class_name(reference, file.text_of(outer))
                    .map(|outer| Type::class(&outer)),
                None => resolver.type_of(first),
            },
        };
        Receiver {
            is_bound: class.is_none() || variable,
            class,
            kind,
        }
    }
}

/// Whether javac collects arguments into an array: a method takes a variable number of them, and none is known to take
/// them as they are given.
fn needs_array(methods: &[&Method], taken: Option<&[Type]>, is_bound: bool) -> bool {
    if !methods.iter().any(|method| method.varargs) {
        return false;
    }
    let Some(taken) = taken else {
        return methods.iter().all(|method| method.varargs);
    };
    let fits = |method: &Method, count: usize| {
        method.parameters.len() == count && (!method.varargs || matches!(taken.last(), Some(Type::Array(_))))
    };
    !methods.iter().any(|method| {
        let on_first = !is_bound && !method.is_static && !taken.is_empty();
        fits(method, taken.len()) || (on_first && fits(method, taken.len() - 1))
    })
}

/// Whether a lambda has to be serializable: its target type, or one of the types of the cast around it, is.
pub fn serializable(resolver: &Resolver, lambda: Node) -> bool {
    let is = |kind: &Type| {
        kind.name()
            .split('&')
            .any(|name| resolver.index.is_subtype(name.trim(), SERIALIZABLE))
    };
    let mut holder = parent(lambda);
    while let Some(around) = holder.filter(|around| around.kind() == "parenthesized_expression") {
        holder = parent(around);
    }
    if let Some(cast) = holder.filter(|around| around.kind() == "cast_expression") {
        let mut cursor = cast.walk();
        let listed: Vec<Node> = cast.children_by_field_name("type", &mut cursor).collect();
        return listed
            .into_iter()
            .filter_map(|written| resolver.type_node(written))
            .any(|kind| is(&kind));
    }
    resolver.type_of(lambda).is_some_and(|target| is(&target))
}
