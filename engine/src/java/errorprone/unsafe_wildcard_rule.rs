//! UnsafeWildcard's walk over a type (Error Prone 2.50.0 `checkForUnsafeWildcards`): arrays give their element, and
//! each type argument of a class type is looked at in order. A `? super L` argument of `G` breaks the bound B of G's
//! parameter there when L is a type variable bounded by `Object` only and is no subtype of B, or, for any other L, when
//! B is a proper subtype of L ("impossible"). Then L itself, an `? extends` bound, or a plain argument is walked one
//! level deeper, its message prefixed with `<i> nested: `. The first finding wins.
use crate::java::types::model::Type;

const OBJECT: &str = "java.lang.Object";

/// The upper bound of a class's type parameter, as the declaration writes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Bound {
    Object,
    /// A class type without type arguments.
    Class(String),
    /// A class type with type arguments: the class and the type as javac prints it.
    Generic(String, String),
    /// Another type parameter of the class, with that one's bound.
    Variable(String, Box<Bound>),
    /// Several bounds: their classes and the type as javac prints it.
    Intersection(Vec<String>, String),
}

impl Bound {
    pub fn printed(&self) -> String {
        match self {
            Bound::Object => OBJECT.to_string(),
            Bound::Class(name) => name.clone(),
            Bound::Generic(_, printed) | Bound::Intersection(_, printed) => printed.clone(),
            Bound::Variable(name, _) => name.clone(),
        }
    }
}

/// What the walk asks about the classes and type variables it meets.
pub trait World {
    /// The bounds of a class's type parameters; `None` when the engine cannot read them as javac does.
    fn bounds(&self, class: &str) -> Option<Vec<Bound>>;
    /// Whether a type variable in scope is bounded by `Object` only; `None` when it is not found.
    fn plain_variable(&self, name: &str) -> Option<bool>;
    /// Whether a class has another among its supertypes.
    fn inherits(&self, class: &str, of: &str) -> bool;
}

#[derive(Debug, PartialEq, Eq)]
pub enum Verdict {
    NoRow,
    Row(String),
    Unsure,
}

/// A type as javac prints it (`Type.toString`): type arguments joined by `,`, wildcards as `?`, `? extends X` and
/// `? super X`, variables by their name. `None` for what the engine's types do not hold the same way.
pub fn printed(kind: &Type) -> Option<String> {
    Some(match kind {
        Type::Primitive(name) => (*name).to_string(),
        Type::Class(name, _) if name.contains('&') || name == "?" || name.is_empty() => return None,
        Type::Class(name, arguments) if arguments.is_empty() => name.clone(),
        Type::Class(name, arguments) => {
            let parts: Option<Vec<String>> = arguments.iter().map(printed).collect();
            format!("{name}<{}>", parts?.join(","))
        }
        Type::Array(element) => format!("{}[]", printed(element)?),
        Type::Variable(name) => name.clone(),
        Type::Wildcard => "?".to_string(),
        Type::Bounded(true, bound) => format!("? super {}", printed(bound)?),
        Type::Bounded(false, bound) => format!("? extends {}", printed(bound)?),
        Type::Null => return None,
    })
}

/// Whether the bound is a subtype of the class type `lower` (`None`: the engine cannot tell), and whether it is the
/// same type.
fn below(world: &dyn World, bound: &Bound, lower: &str, arguments: &[Type]) -> Option<(bool, bool)> {
    let plain = arguments.is_empty();
    match bound {
        Bound::Object => Some((lower == OBJECT && plain, lower == OBJECT && plain)),
        _ if lower == OBJECT && plain => Some((true, false)),
        Bound::Class(name) if name == lower => plain.then_some((true, true)),
        Bound::Class(name) if world.inherits(name, lower) => plain.then_some((true, false)),
        Bound::Class(_) => Some((false, false)),
        Bound::Generic(name, _) => (name != lower && !world.inherits(name, lower)).then_some((false, false)),
        Bound::Intersection(names, _) => names
            .iter()
            .all(|name| name != lower && !world.inherits(name, lower))
            .then_some((false, false)),
        Bound::Variable(_, inner) => below(world, inner, lower, arguments).map(|(sub, _)| (sub, false)),
    }
}

enum Decision {
    Keeps,
    Breaks(&'static str),
}

/// Whether `? super lower` breaks the bound of the parameter it fills.
fn decide(world: &dyn World, bound: &Bound, lower: &Type) -> Option<Decision> {
    if *bound == Bound::Object {
        return Some(Decision::Keeps);
    }
    match lower {
        Type::Variable(name) => {
            // A variable bounded by `Object` only is a subtype of no bound but `Object`; one with another bound is a
            // supertype of no class.
            Some(if world.plain_variable(name)? {
                Decision::Breaks("")
            } else {
                Decision::Keeps
            })
        }
        Type::Class(name, arguments) => {
            let (sub, same) = below(world, bound, name, arguments)?;
            Some(if sub && !same {
                Decision::Breaks("impossible ")
            } else {
                Decision::Keeps
            })
        }
        Type::Array(_) => Some(Decision::Keeps),
        _ => None,
    }
}

/// The finding for a type, with Error Prone's message.
pub fn check(world: &dyn World, header: &str, target: &Type) -> Verdict {
    let mut kind = target;
    while let Type::Array(element) = kind {
        kind = element;
    }
    let Type::Class(name, arguments) = kind else {
        return Verdict::NoRow;
    };
    if name.contains('&') {
        return Verdict::Unsure;
    }
    let mut bounds = None;
    for (position, argument) in arguments.iter().enumerate() {
        let nested = format!("{header}{position} nested: ");
        let deeper = match argument {
            Type::Bounded(true, lower) => {
                if bounds.is_none() {
                    bounds = world.bounds(name);
                }
                let Some(bound) = bounds.as_ref().and_then(|bounds| bounds.get(position)) else {
                    return Verdict::Unsure;
                };
                match decide(world, bound, lower) {
                    None => return Verdict::Unsure,
                    Some(Decision::Breaks(impossible)) => {
                        let Some(shown) = printed(kind) else {
                            return Verdict::Unsure;
                        };
                        let upper = bound.printed();
                        return Verdict::Row(format!(
                            "{header}{shown} because of {impossible}type argument {position} with implicit upper bound {upper}"
                        ));
                    }
                    Some(Decision::Keeps) => check(world, &nested, lower),
                }
            }
            Type::Bounded(false, upper) => check(world, &nested, upper),
            other => check(world, &nested, other),
        };
        if deeper != Verdict::NoRow {
            return deeper;
        }
    }
    Verdict::NoRow
}

/// Whether a type holds a `? super` argument anywhere: the walk can report nothing in one that holds none.
pub fn has_lower_bound(kind: &Type) -> bool {
    match kind {
        Type::Bounded(true, _) => true,
        Type::Bounded(false, inner) | Type::Array(inner) => has_lower_bound(inner),
        Type::Class(_, arguments) => arguments.iter().any(has_lower_bound),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixed;

    impl World for Fixed {
        fn bounds(&self, class: &str) -> Option<Vec<Bound>> {
            match class {
                "w.Box" => Some(vec![Bound::Class("java.lang.Number".into())]),
                "w.Two" => Some(vec![
                    Bound::Object,
                    Bound::Variable("A".into(), Box::new(Bound::Object)),
                ]),
                "w.Gen" => Some(vec![Bound::Generic(
                    "java.lang.Comparable".into(),
                    "java.lang.Comparable<T>".into(),
                )]),
                "java.util.List" | "java.util.Map" => Some(vec![Bound::Object, Bound::Object]),
                _ => None,
            }
        }
        fn plain_variable(&self, name: &str) -> Option<bool> {
            match name {
                "U" => Some(true),
                "N" => Some(false),
                _ => None,
            }
        }
        fn inherits(&self, class: &str, of: &str) -> bool {
            class == "java.lang.Integer" && of == "java.lang.Number"
                || class == "java.lang.Number" && of == "java.io.Serializable"
        }
    }

    fn class(name: &str, arguments: Vec<Type>) -> Type {
        Type::Class(name.to_string(), arguments)
    }

    fn lower(kind: Type) -> Type {
        Type::Bounded(true, Box::new(kind))
    }

    #[test]
    fn a_plain_variable_below_a_bounded_parameter_breaks_it() {
        let target = class("w.Box", vec![lower(Type::Variable("U".into()))]);
        assert_eq!(
            check(&Fixed, "H: ", &target),
            Verdict::Row(
                "H: w.Box<? super U> because of type argument 0 with implicit upper bound java.lang.Number".into()
            )
        );
        let bounded = class("w.Box", vec![lower(Type::Variable("N".into()))]);
        assert_eq!(check(&Fixed, "H: ", &bounded), Verdict::NoRow);
    }

    #[test]
    fn a_class_above_the_bound_is_impossible_and_the_bound_itself_is_not() {
        let object = class("w.Box", vec![lower(Type::class(OBJECT))]);
        assert_eq!(check(&Fixed, "", &object), Verdict::Row("w.Box<? super java.lang.Object> because of impossible type argument 0 with implicit upper bound java.lang.Number".into()));
        let serializable = class("w.Box", vec![lower(Type::class("java.io.Serializable"))]);
        assert!(matches!(check(&Fixed, "", &serializable), Verdict::Row(_)));
        for keeps in ["java.lang.Number", "java.lang.Integer", "java.lang.String"] {
            assert_eq!(
                check(&Fixed, "", &class("w.Box", vec![lower(Type::class(keeps))])),
                Verdict::NoRow,
                "{keeps}"
            );
        }
    }

    #[test]
    fn nesting_arrays_and_variable_bounds_follow_error_prone() {
        let inner = class("w.Box", vec![lower(Type::Variable("U".into()))]);
        let map = class(
            "java.util.Map",
            vec![Type::class("java.lang.String"), Type::Array(Box::new(inner))],
        );
        assert_eq!(
            check(&Fixed, "", &map),
            Verdict::Row(
                "1 nested: w.Box<? super U> because of type argument 0 with implicit upper bound java.lang.Number"
                    .into()
            )
        );
        let two = class(
            "w.Two",
            vec![Type::Variable("U".into()), lower(Type::Variable("U".into()))],
        );
        assert_eq!(
            check(&Fixed, "", &two),
            Verdict::Row("w.Two<U,? super U> because of type argument 1 with implicit upper bound A".into())
        );
        let two_object = class("w.Two", vec![Type::class(OBJECT), lower(Type::class(OBJECT))]);
        assert!(
            matches!(check(&Fixed, "", &two_object), Verdict::Row(message) if message.contains("impossible type argument 1 with implicit upper bound A"))
        );
        let generic = class("w.Gen", vec![lower(Type::class("java.lang.Comparable"))]);
        assert_eq!(check(&Fixed, "", &generic), Verdict::Unsure);
        let unknown = class("w.Gone", vec![lower(Type::Variable("U".into()))]);
        assert_eq!(check(&Fixed, "", &unknown), Verdict::Unsure);
        let unbounded = class("java.util.List", vec![lower(Type::Variable("Q".into()))]);
        assert_eq!(check(&Fixed, "", &unbounded), Verdict::NoRow);
    }
}
