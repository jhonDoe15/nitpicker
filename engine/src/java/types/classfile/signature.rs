//! Descriptors and generic signatures.
use super::dotted;
use crate::java::types::model::{OBJECT, Type};

/// Reads descriptors and generic signatures; both use the same grammar for the parts read here.
pub(super) struct Signature<'a> {
    text: &'a [u8],
    at: usize,
    /// The first bound of each type parameter read last, type arguments kept.
    pub(super) written_bounds: Vec<Type>,
    /// A bound of a type parameter read last names another type variable.
    pub(super) linked_bounds: bool,
    /// The type arguments written on a class around a member class, which the type read for it does not keep.
    pub(super) outer_arguments: Vec<Type>,
    /// Bounded wildcards keep their kind, for the supertypes kept in `ClassInfo::bounded_supers`.
    bounded: bool,
}

impl<'a> Signature<'a> {
    pub(super) fn new(text: &'a [u8]) -> Signature<'a> {
        Signature {
            text,
            at: 0,
            written_bounds: Vec::new(),
            linked_bounds: false,
            outer_arguments: Vec::new(),
            bounded: false,
        }
    }

    /// Reads a signature with a bounded wildcard in it, and keeps the kind of the bounds.
    pub(super) fn with_bounds(text: &'a [u8]) -> Option<Signature<'a>> {
        has_bounds(text).then(|| Signature {
            bounded: true,
            ..Signature::new(text)
        })
    }

    /// The supertypes of a class, after `type_parameters` has read its own; then the same with the kind of bounds kept,
    /// when one of them has a bounded wildcard.
    pub(super) fn supertypes(&mut self) -> (Vec<Type>, Vec<Type>) {
        let start = self.at;
        let supers = std::iter::from_fn(|| self.kind()).collect();
        if !has_bounds(&self.text[start..]) {
            return (supers, Vec::new());
        }
        let mut again = Signature {
            at: start,
            bounded: true,
            ..Signature::new(self.text)
        };
        (supers, std::iter::from_fn(|| again.kind()).collect())
    }

    fn peek(&self) -> Option<u8> {
        self.text.get(self.at).copied()
    }
    fn word(&mut self, stops: &[u8]) -> Option<&'a str> {
        let length = self.text[self.at..].iter().position(|byte| stops.contains(byte))?;
        let word = std::str::from_utf8(&self.text[self.at..self.at + length]).ok()?;
        self.at += length;
        Some(word)
    }
    fn arguments(&mut self) -> Option<Vec<Type>> {
        let mut arguments = Vec::new();
        if self.peek() != Some(b'<') {
            return Some(arguments);
        }
        self.at += 1;
        while self.peek()? != b'>' {
            match self.peek()? {
                b'*' => {
                    self.at += 1;
                    arguments.push(Type::Wildcard);
                }
                tag @ (b'+' | b'-') => {
                    self.at += 1;
                    let bound = self.kind()?;
                    arguments.push(if self.bounded {
                        Type::Bounded(tag == b'-', Box::new(bound))
                    } else {
                        bound
                    });
                }
                _ => arguments.push(self.kind()?),
            }
        }
        self.at += 1;
        Some(arguments)
    }
    pub(super) fn kind(&mut self) -> Option<Type> {
        let tag = self.peek()?;
        self.at += 1;
        Some(match tag {
            b'B' => Type::Primitive("byte"),
            b'C' => Type::Primitive("char"),
            b'D' => Type::Primitive("double"),
            b'F' => Type::Primitive("float"),
            b'I' => Type::Primitive("int"),
            b'J' => Type::Primitive("long"),
            b'S' => Type::Primitive("short"),
            b'Z' => Type::Primitive("boolean"),
            b'V' => Type::Primitive("void"),
            b'[' => Type::Array(Box::new(self.kind()?)),
            b'T' => {
                let name = self.word(b";")?.to_string();
                self.at += 1;
                Type::Variable(name)
            }
            b'L' => {
                let mut name = dotted(self.word(b"<;.")?);
                let mut arguments = self.arguments()?;
                while self.peek()? == b'.' {
                    self.at += 1;
                    name = format!("{name}.{}", dotted(self.word(b"<;.")?));
                    self.outer_arguments.append(&mut arguments);
                    arguments = self.arguments()?;
                }
                self.at += 1;
                Type::Class(name, arguments)
            }
            _ => return None,
        })
    }
    pub(super) fn type_parameters(&mut self) -> Option<Vec<(String, Type)>> {
        let mut parameters = Vec::new();
        self.written_bounds.clear();
        self.linked_bounds = false;
        if self.peek() != Some(b'<') {
            return Some(parameters);
        }
        self.at += 1;
        while self.peek()? != b'>' {
            let name = self.word(b":")?.to_string();
            let mut bounds = Vec::new();
            while self.peek()? == b':' {
                self.at += 1;
                if self.peek()? != b':' {
                    bounds.push(self.kind()?);
                }
            }
            self.linked_bounds |= bounds
                .iter()
                .any(|bound| bound.contains(&|part| matches!(part, Type::Variable(other) if *other != name)));
            if bounds.len() > 1 {
                bounds.retain(|kind| *kind != Type::class(OBJECT));
            }
            self.written_bounds
                .push(bounds.first().cloned().unwrap_or(Type::class(OBJECT)));
            let several = bounds.len() > 1 && bounds.iter().all(|kind| matches!(kind, Type::Class(..)));
            let joined = several.then(|| Type::class(&bounds.iter().map(Type::name).collect::<Vec<_>>().join("&")));
            let bound = match joined.or_else(|| bounds.into_iter().next()) {
                Some(kind @ Type::Class(..)) if several => Some(kind),
                Some(Type::Variable(other)) => parameters
                    .iter()
                    .find(|(known, _)| *known == other)
                    .map(|(_, kind): &(String, Type)| kind.clone()),
                Some(kind) => Some(kind.erased()),
                None => None,
            };
            parameters.push((name, bound.unwrap_or(Type::class(OBJECT))));
        }
        self.at += 1;
        Some(parameters)
    }
    pub(super) fn method(&mut self) -> Option<(Vec<(String, Type)>, Vec<Type>, Type)> {
        let type_parameters = self.type_parameters()?;
        if self.peek()? != b'(' {
            return None;
        }
        self.at += 1;
        let mut parameters = Vec::new();
        while self.peek()? != b')' {
            parameters.push(self.kind()?);
        }
        self.at += 1;
        Some((type_parameters, parameters, self.kind()?))
    }
    /// The `throws` part, after `method` has read the rest.
    pub(super) fn throws(&mut self) -> Vec<Type> {
        let mut listed = Vec::new();
        while self.peek() == Some(b'^') {
            self.at += 1;
            match self.kind() {
                Some(kind) => listed.push(kind),
                None => break,
            }
        }
        listed
    }
}

fn has_bounds(text: &[u8]) -> bool {
    text.iter().any(|byte| matches!(byte, b'+' | b'-'))
}

pub(super) fn has_bounded(kind: &Type) -> bool {
    kind.contains(&|part| matches!(part, Type::Bounded(..)))
}

/// One type of a descriptor or generic signature, printed the way javac prints a type.
fn show_type(text: &[u8], at: &mut usize) -> Option<String> {
    let tag = *text.get(*at)?;
    *at += 1;
    let primitive = match tag {
        b'B' => "byte",
        b'C' => "char",
        b'D' => "double",
        b'F' => "float",
        b'I' => "int",
        b'J' => "long",
        b'S' => "short",
        b'Z' => "boolean",
        b'V' => "void",
        b'[' => return Some(format!("{}[]", show_type(text, at)?)),
        b'L' => return show_class(text, at),
        b'T' => {
            let end = *at + text[*at..].iter().position(|byte| *byte == b';')?;
            let name = String::from_utf8_lossy(&text[*at..end]).into_owned();
            *at = end + 1;
            return Some(name);
        }
        _ => return None,
    };
    Some(primitive.to_string())
}

fn show_class(text: &[u8], at: &mut usize) -> Option<String> {
    let mut out = String::new();
    loop {
        let next = *text.get(*at)?;
        *at += 1;
        match next {
            b';' => return Some(out),
            b'<' => {
                let given = show_arguments(text, at)?;
                out.push('<');
                out.push_str(&given.join(","));
                out.push('>');
            }
            b'/' | b'$' | b'.' => out.push('.'),
            other => out.push(other as char),
        }
    }
}

fn show_arguments(text: &[u8], at: &mut usize) -> Option<Vec<String>> {
    let mut given = Vec::new();
    loop {
        let bound = match *text.get(*at)? {
            b'>' => break,
            b'*' => {
                *at += 1;
                given.push("?".to_string());
                continue;
            }
            b'+' => "? extends ",
            b'-' => "? super ",
            _ => "",
        };
        *at += usize::from(!bound.is_empty());
        given.push(format!("{bound}{}", show_type(text, at)?));
    }
    *at += 1;
    Some(given)
}

/// The parameter types of a method descriptor or signature, as javac prints them.
pub(super) fn show_parameters(text: &[u8], varargs: bool) -> Option<String> {
    let mut at = text.iter().position(|byte| *byte == b'(')? + 1;
    let mut all = Vec::new();
    while *text.get(at)? != b')' {
        all.push(show_type(text, &mut at)?);
    }
    if let Some(last) = all.last_mut().filter(|last| varargs && last.ends_with("[]")) {
        last.truncate(last.len() - 2);
        last.push_str("...");
    }
    Some(all.join(","))
}
