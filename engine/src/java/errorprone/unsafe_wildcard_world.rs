//! What UnsafeWildcard's walk asks about classes, read the way javac reads them: the bounds of a class's type
//! parameters from its declaration (a source file, read again when it is another one) or its class file's signature,
//! the type variables in scope at a site, and supertypes. A class nested in a generic class prints with its outer
//! class's type arguments, which the engine's types do not keep, so its bounds are not given.
use super::Context;
use super::unsafe_wildcard_rule::{Bound, World, printed};
use crate::engine::source::{SourceFile, children, named_children, walk};
use crate::java::types::model::{Method, Type};
use crate::java::types::scope::{FileScope, Resolver, TYPE_DECLARATIONS, type_parameter};
use crate::java::types::super_wildcards::{TypeParameter, WrittenSafety};
use tree_sitter::Node;

const OBJECT: &str = "java.lang.Object";

pub struct Classes<'c> {
    pub context: &'c Context<'c>,
    pub safety: WrittenSafety<'c>,
}

/// The classes, asked from one place of the file, where its type variables are in scope.
pub struct At<'w, 'c> {
    pub classes: &'w Classes<'c>,
    pub at: Node<'w>,
}

/// A bound as a class file's signature writes it, read into the engine's types.
struct Signature<'s> {
    text: &'s [u8],
    at: usize,
}

impl Signature<'_> {
    fn next(&mut self) -> Option<u8> {
        let byte = *self.text.get(self.at)?;
        self.at += 1;
        Some(byte)
    }

    fn until(&mut self, stops: &[u8]) -> Option<String> {
        let start = self.at;
        while !stops.contains(self.text.get(self.at)?) {
            self.at += 1;
        }
        String::from_utf8(self.text[start..self.at].to_vec()).ok()
    }

    fn argument(&mut self) -> Option<Type> {
        match *self.text.get(self.at)? {
            b'*' => {
                self.at += 1;
                Some(Type::Wildcard)
            }
            b'+' | b'-' => {
                let lower = self.next()? == b'-';
                Some(Type::Bounded(lower, Box::new(self.reference()?)))
            }
            _ => self.reference(),
        }
    }

    fn reference(&mut self) -> Option<Type> {
        match self.next()? {
            b'L' => {
                let name = self.until(b"<;.")?.replace(['/', '$'], ".");
                let mut arguments = Vec::new();
                if self.text.get(self.at) == Some(&b'<') {
                    self.at += 1;
                    while self.text.get(self.at)? != &b'>' {
                        arguments.push(self.argument()?);
                    }
                    self.at += 1;
                }
                (self.next()? == b';').then_some(Type::Class(name, arguments))
            }
            b'T' => {
                let name = self.until(b";")?;
                self.at += 1;
                Some(Type::Variable(name))
            }
            b'[' => Some(Type::Array(Box::new(self.reference()?))),
            _ => None,
        }
    }
}

/// The return type a method's generic signature writes.
fn signature_return(text: &str) -> Option<Type> {
    let after = &text[text.find(')')? + 1..];
    let returned = after.split('^').next()?;
    let primitive = match returned {
        "V" => Some("void"),
        "Z" => Some("boolean"),
        "B" => Some("byte"),
        "C" => Some("char"),
        "S" => Some("short"),
        "I" => Some("int"),
        "J" => Some("long"),
        "F" => Some("float"),
        "D" => Some("double"),
        _ => None,
    };
    match primitive {
        Some(name) => Some(Type::Primitive(name)),
        None => read_signature(returned),
    }
}

fn read_signature(text: &str) -> Option<Type> {
    let mut reader = Signature {
        text: text.as_bytes(),
        at: 0,
    };
    let kind = reader.reference()?;
    (reader.at == text.len()).then_some(kind)
}

/// The bounds of a list of type parameters, each written as the engine's type.
fn classify(parameters: &[(String, Vec<Type>)]) -> Option<Vec<Bound>> {
    fn one(parameters: &[(String, Vec<Type>)], bounds: &[Type], depth: usize) -> Option<Bound> {
        match bounds {
            [] => Some(Bound::Object),
            [Type::Class(name, arguments)] if arguments.is_empty() => Some(if name == OBJECT {
                Bound::Object
            } else {
                Bound::Class(name.clone())
            }),
            [kind @ Type::Class(name, _)] => Some(Bound::Generic(name.clone(), printed(kind)?)),
            [Type::Variable(name)] if depth < 8 => {
                let (_, inner) = parameters.iter().find(|(other, _)| other == name)?;
                Some(Bound::Variable(
                    name.clone(),
                    Box::new(one(parameters, inner, depth + 1)?),
                ))
            }
            [_] => None,
            several => {
                let names: Option<Vec<String>> = several
                    .iter()
                    .map(|kind| matches!(kind, Type::Class(..)).then(|| kind.name()))
                    .collect();
                let shown: Option<Vec<String>> = several.iter().map(printed).collect();
                Some(Bound::Intersection(names?, shown?.join("&")))
            }
        }
    }
    parameters
        .iter()
        .map(|(_, bounds)| one(parameters, bounds, 0))
        .collect()
}

impl Classes<'_> {
    fn from_class_file(&self, class: &str) -> Option<Vec<Bound>> {
        let read = self.safety.class_file_parameters(class)?;
        let parameters: Option<Vec<(String, Vec<Type>)>> = read
            .iter()
            .map(|TypeParameter { name, bounds }| {
                Some((
                    name.clone(),
                    bounds
                        .iter()
                        .map(|bound| read_signature(bound))
                        .collect::<Option<Vec<Type>>>()?,
                ))
            })
            .collect();
        classify(&parameters?)
    }

    fn from_declaration(&self, file: &SourceFile, scope: &FileScope, class: &str) -> Option<Vec<Bound>> {
        let declaration = declaration_named(file, scope, class)?;
        let resolver = Resolver::new(self.context.resolver.index, file, scope).printing();
        let mut parameters = Vec::new();
        let list = declaration.child_by_field_name("type_parameters").or_else(|| {
            children(declaration)
                .into_iter()
                .find(|part| part.kind() == "type_parameters")
        });
        for parameter in list
            .map(named_children)
            .unwrap_or_default()
            .into_iter()
            .filter(|part| part.kind() == "type_parameter")
        {
            if children(parameter)
                .iter()
                .any(|part| part.kind().ends_with("annotation"))
            {
                return None;
            }
            let name = children(parameter)
                .into_iter()
                .find(|part| matches!(part.kind(), "type_identifier" | "identifier"))?;
            let written = children(parameter)
                .into_iter()
                .find(|part| part.kind() == "type_bound")
                .map(named_children)
                .unwrap_or_default();
            let mut bounds = Vec::new();
            for bound in written {
                if annotated(bound) {
                    return None;
                }
                bounds.push(resolver.generic_type_node(bound)?);
            }
            parameters.push((file.text_of(name).to_string(), bounds));
        }
        classify(&parameters)
    }

    fn bounds_of(&self, class: &str) -> Option<Vec<Bound>> {
        let index = self.context.resolver.index;
        let outer = class.rsplit_once('.').and_then(|(outer, _)| index.get(outer));
        if outer.is_some_and(|outer| !outer.type_parameters.is_empty()) {
            return None;
        }
        if !index.from_source(class) {
            return index.has(class).then(|| self.from_class_file(class)).flatten();
        }
        let path = self.context.project.sources.get(class)?;
        if *path == self.context.file.path {
            return self.from_declaration(self.context.file, self.context.resolver.scope, class);
        }
        let parsed = super::null_check_places::parsed(self.context.project.run, path)?;
        let (file, scope) = &*parsed;
        if file.tree.root_node().has_error() || file.text.contains("\\u") {
            return None;
        }
        self.from_declaration(file, scope, class)
    }
}

impl Classes<'_> {
    /// The return type of an interface's method with its wildcards, which the index's types replace by their bounds:
    /// read again from the source declaration or the class file's signature.
    pub fn method_return(&self, class: &str, method: &Method) -> Option<Type> {
        let index = self.context.resolver.index;
        if !index.from_source(class) {
            let [only] = self.safety.method_signatures(class, &method.name)?.try_into().ok()?;
            return signature_return(&only);
        }
        let path = self.context.project.sources.get(class)?;
        let parsed = if *path == self.context.file.path {
            None
        } else {
            Some(super::null_check_places::parsed(self.context.project.run, path)?)
        };
        let (file, scope) = match &parsed {
            Some(parsed) => (&parsed.0, &parsed.1),
            None => (self.context.file, self.context.resolver.scope),
        };
        let declaration = declaration_named(file, scope, class)?;
        let body = declaration
            .child_by_field_name("body")
            .map(children)
            .unwrap_or_default();
        let count = |member: Node| {
            member.child_by_field_name("parameters").map_or(0, |list| {
                named_children(list)
                    .into_iter()
                    .filter(|part| part.kind().ends_with("parameter"))
                    .count()
            })
        };
        let mut members = body.into_iter().filter(|member| {
            member.kind() == "method_declaration"
                && member
                    .child_by_field_name("name")
                    .is_some_and(|name| file.text_of(name) == method.name)
                && count(*member) == method.parameters.len()
        });
        let member = members.next()?;
        if members.next().is_some() || annotated(member.child_by_field_name("type")?) {
            return None;
        }
        Resolver::new(index, file, scope)
            .printing()
            .generic_declared_type(member, None)
    }
}

fn declaration_named<'t>(file: &'t SourceFile, scope: &FileScope, class: &str) -> Option<Node<'t>> {
    let mut declaration = None;
    walk(file.tree.root_node(), |node| {
        if declaration.is_none()
            && TYPE_DECLARATIONS.contains(&node.kind())
            && scope.names.get(&node.id()).is_some_and(|name| name == class)
        {
            declaration = Some(node);
        }
    });
    declaration
}

/// Whether a written node holds an annotation.
pub fn annotated(node: Node) -> bool {
    let mut found = false;
    walk(node, |part| {
        found |= matches!(part.kind(), "marker_annotation" | "annotation")
    });
    found
}

impl World for At<'_, '_> {
    fn bounds(&self, class: &str) -> Option<Vec<Bound>> {
        self.classes.bounds_of(class)
    }

    fn plain_variable(&self, name: &str) -> Option<bool> {
        let context = self.classes.context;
        let parameter = type_parameter(context.file, self.at, name)?;
        let written = children(parameter)
            .into_iter()
            .find(|part| part.kind() == "type_bound")
            .map(named_children)
            .unwrap_or_default();
        Some(match written.as_slice() {
            [] => true,
            [only] => context
                .resolver
                .printing()
                .generic_type_node(*only)
                .is_some_and(|kind| kind == Type::class(OBJECT)),
            _ => false,
        })
    }

    fn inherits(&self, class: &str, of: &str) -> bool {
        self.classes
            .context
            .resolver
            .index
            .lineage(class)
            .iter()
            .any(|ancestor| ancestor == of)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signatures_read_into_types() {
        assert_eq!(
            read_signature("Ljava/lang/Number;"),
            Some(Type::class("java.lang.Number"))
        );
        assert_eq!(
            read_signature("Ljava/lang/Comparable<-TT;>;"),
            Some(Type::Class(
                "java.lang.Comparable".into(),
                vec![Type::Bounded(true, Box::new(Type::Variable("T".into())))]
            ))
        );
        assert_eq!(read_signature("Lp/Outer$In<*+[I>;"), None);
        assert_eq!(
            read_signature("Lp/Outer$In<*>;"),
            Some(Type::Class("p.Outer.In".into(), vec![Type::Wildcard]))
        );
        assert_eq!(read_signature("Lp/A<TT;>.B;"), None);
    }

    #[test]
    fn bounds_follow_variables_and_print_intersections() {
        let number = Type::class("java.lang.Number");
        let parameters = vec![
            ("A".to_string(), vec![]),
            ("B".to_string(), vec![Type::Variable("A".into())]),
            (
                "C".to_string(),
                vec![number.clone(), Type::class("java.io.Serializable")],
            ),
        ];
        assert_eq!(
            classify(&parameters),
            Some(vec![
                Bound::Object,
                Bound::Variable("A".into(), Box::new(Bound::Object)),
                Bound::Intersection(
                    vec!["java.lang.Number".into(), "java.io.Serializable".into()],
                    "java.lang.Number&java.io.Serializable".into()
                ),
            ])
        );
        assert_eq!(classify(&[("T".to_string(), vec![Type::Variable("Q".into())])]), None);
    }
}
