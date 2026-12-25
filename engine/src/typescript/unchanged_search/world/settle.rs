//! Follows the names in a type to what they stand for.
use super::{Typed, World};
use crate::typescript::unchanged_search::code::types::{Declared, Type};

const MAX_DEPTH: usize = 12;
const LISTS: [&str; 9] = [
    "Array",
    "ReadonlyArray",
    "Set",
    "ReadonlySet",
    "Iterable",
    "IterableIterator",
    "ArrayLike",
    "NodeListOf",
    "MapIterator",
];
const SAME: [&str; 10] = [
    "Partial",
    "Required",
    "Readonly",
    "NonNullable",
    "Pick",
    "Omit",
    "Exclude",
    "Extract",
    "DeepReadonly",
    "Awaited",
];
const PLAIN: [&str; 4] = ["Uppercase", "Lowercase", "Capitalize", "PropertyKey"];

impl World {
    pub fn settled(&self, module: usize, written: &Type) -> Typed {
        self.settle(module, written, 0)
    }

    fn settle(&self, module: usize, written: &Type, depth: usize) -> Typed {
        let same = |written: Type| Typed { module, written };
        if depth > MAX_DEPTH || !self.step() {
            return same(Type::Unknown);
        }
        match written {
            Type::Named(name, given) => {
                let first = || given.first().cloned().unwrap_or(Type::Unknown);
                if let Some((home, name)) = self.type_home(module, name) {
                    return self.declared(home, &name, depth);
                }
                match name.as_str() {
                    name if LISTS.contains(&name) => same(Type::List(Box::new(first()))),
                    name if SAME.contains(&name) => self.settle(module, &first(), depth + 1),
                    name if PLAIN.contains(&name) => same(Type::Plain),
                    "Record" => {
                        let value = given.get(1).cloned().unwrap_or(Type::Unknown);
                        same(Type::Record(Box::new(first()), Box::new(value)))
                    }
                    _ => same(written.clone()),
                }
            }
            Type::Union(parts) => {
                let nothing = |part: &&Type| !matches!(part, Type::Plain | Type::Literal);
                let mut kept = parts.iter().filter(nothing);
                match (kept.next(), kept.next()) {
                    (Some(only), None) if parts.len() > 1 => self.settle(module, only, depth + 1),
                    (None, _) if parts.iter().all(|part| *part == Type::Literal) => same(written.clone()),
                    (None, _) => same(Type::Plain),
                    _ => same(written.clone()),
                }
            }
            Type::Both(parts) => self.joined(module, parts, depth),
            Type::MemberOf(object, key) => match (&**object, &**key) {
                (Type::Of(_), _) | (_, Type::Literal) => same(Type::Unknown),
                (object, _) => {
                    let object = self.settle(module, object, depth + 1);
                    match object.written {
                        Type::List(element) => self.settle(object.module, &element, depth + 1),
                        _ => same(Type::Unknown),
                    }
                }
            },
            _ => same(written.clone()),
        }
    }

    fn declared(&self, home: usize, name: &str, depth: usize) -> Typed {
        let code = self.module(home);
        let written = match &code.types[name] {
            Declared::Alias(alias) => return self.settle(home, alias, depth + 1),
            Declared::Enum => Type::Enum,
            Declared::Class(class) => Type::Instance(*class),
            Declared::Interface { shape, extends } => {
                if extends.is_empty() {
                    shape.clone()
                } else {
                    let parts: Vec<Type> = [shape.clone()].into_iter().chain(extends.iter().cloned()).collect();
                    return self.joined(home, &parts, depth);
                }
            }
        };
        Typed { module: home, written }
    }

    /// Several shapes as one. Members of a shape from another module are not followed further.
    fn joined(&self, module: usize, parts: &[Type], depth: usize) -> Typed {
        let (mut all, mut one) = (Vec::new(), None);
        for part in parts {
            let part = self.settle(module, part, depth + 1);
            match part.written {
                Type::Shape { members, index } => {
                    let here = part.module == module;
                    all.extend(members.into_iter().map(|(name, written)| {
                        (
                            name,
                            if here || written == Type::Plain {
                                written
                            } else {
                                Type::Unknown
                            },
                        )
                    }));
                    one = one.or(index);
                }
                Type::Unknown => {}
                other => {
                    return Typed {
                        module: part.module,
                        written: other,
                    };
                }
            }
        }
        Typed {
            module,
            written: Type::Shape {
                members: all,
                index: one,
            },
        }
    }

    /// The type of the elements of a list.
    pub fn element(&self, list: &Typed) -> Typed {
        let written = match &list.written {
            Type::List(element) => (**element).clone(),
            Type::Tuple(parts) => parts.first().cloned().unwrap_or(Type::Unknown),
            Type::Named(name, given) if name.ends_with("Map") => Type::Tuple(given.clone()),
            Type::Plain | Type::Literal => Type::Plain,
            _ => Type::Unknown,
        };
        self.settled(list.module, &written)
    }

    pub fn member_type(&self, object: &Typed, name: &str) -> Typed {
        let written = match &object.written {
            Type::Shape { members, index } => {
                let named = members
                    .iter()
                    .find(|(known, _)| known == name)
                    .map(|(_, written)| written.clone());
                named.or_else(|| index.as_deref().cloned()).unwrap_or(Type::Unknown)
            }
            Type::Record(_, value) => (**value).clone(),
            Type::List(_) | Type::Tuple(_) if name == "length" || name == "size" => Type::Plain,
            Type::Named(_, _) if name == "size" => Type::Plain,
            Type::Plain | Type::Literal => Type::Plain,
            Type::Instance(class) => {
                let code = self.module(object.module);
                let field = code.classes[*class].fields.iter().find(|field| field.name == name);
                match field {
                    Some(field) if field.written.is_none() => {
                        return field
                            .value
                            .map_or_else(|| self.unknown(), |value| self.type_of(object.module, value));
                    }
                    field => field.and_then(|field| field.written.clone()).unwrap_or(Type::Unknown),
                }
            }
            _ => Type::Unknown,
        };
        self.settled(object.module, &written)
    }

    pub fn unknown(&self) -> Typed {
        Typed {
            module: 0,
            written: Type::Unknown,
        }
    }
}
