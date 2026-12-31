mod annotations;

use super::build::{Builder, Draft, group, is_annotation, kids, leaf, named, spanning, token};
use crate::java::annotations_run::run_from;
use tree_sitter::Node;

fn primitive(text: &str) -> &'static str {
    match text {
        "byte" => "LITERAL_BYTE",
        "short" => "LITERAL_SHORT",
        "int" => "LITERAL_INT",
        "long" => "LITERAL_LONG",
        "char" => "LITERAL_CHAR",
        "float" => "LITERAL_FLOAT",
        "double" => "LITERAL_DOUBLE",
        "boolean" => "LITERAL_BOOLEAN",
        "void" => "LITERAL_VOID",
        _ => "IDENT",
    }
}

fn modifier(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "public" => "LITERAL_PUBLIC",
        "protected" => "LITERAL_PROTECTED",
        "private" => "LITERAL_PRIVATE",
        "static" => "LITERAL_STATIC",
        "final" => "FINAL",
        "abstract" => "ABSTRACT",
        "strictfp" => "STRICTFP",
        "default" => "LITERAL_DEFAULT",
        "native" => "LITERAL_NATIVE",
        "transient" => "LITERAL_TRANSIENT",
        "volatile" => "LITERAL_VOLATILE",
        "synchronized" => "LITERAL_SYNCHRONIZED",
        "sealed" => "LITERAL_SEALED",
        "non-sealed" => "LITERAL_NON_SEALED",
        _ => return None,
    })
}

impl Builder<'_> {
    pub fn type_token(&self, node: Node) -> Draft {
        group("TYPE", self.type_parts(node))
    }

    /// A type as the flat list of tokens Checkstyle keeps for it: `Map.Entry<K>[]` is DOT and ARRAY_DECLARATOR.
    pub fn type_parts(&self, node: Node) -> Vec<Draft> {
        match node.kind() {
            "identifier" | "type_identifier" => self.dotted_name((node.start_byte(), node.end_byte())),
            "integral_type" | "floating_point_type" | "boolean_type" | "void_type" => {
                vec![leaf(primitive(self.text(node)), node)]
            }
            "scoped_identifier" => self.name(node),
            "generic_type" => self.generic(node),
            "scoped_type_identifier" => self.scoped(node),
            "array_type" => {
                let mut parts = Vec::new();
                for child in kids(node) {
                    parts.extend(if child.kind() == "dimensions" {
                        self.dimensions(child)
                    } else {
                        self.type_parts(child)
                    });
                }
                parts
            }
            "annotated_type" => {
                let (annotations, types): (Vec<_>, Vec<_>) = kids(node).into_iter().partition(is_annotation);
                let mut parts = self.annotations(&annotations);
                parts.extend(types.into_iter().flat_map(|child| self.type_parts(child)));
                parts
            }
            _ => self.unknown(),
        }
    }

    fn generic(&self, node: Node) -> Vec<Draft> {
        let mut parts = Vec::new();
        for child in kids(node) {
            if child.kind() == "type_arguments" {
                let arguments = self.type_arguments(child);
                match parts.last_mut() {
                    Some(Draft { kind: "DOT", kids, .. }) => kids.push(arguments),
                    _ => parts.push(arguments),
                }
            } else {
                parts.extend(self.type_parts(child));
            }
        }
        parts
    }

    fn scoped(&self, node: Node) -> Vec<Draft> {
        let children = kids(node);
        let Some(dot) = children.iter().position(|child| child.kind() == ".") else {
            return self.unknown();
        };
        let mut parts = Vec::new();
        for child in children[..dot].iter() {
            parts.extend(self.type_parts(*child));
        }
        let (annotations, names): (Vec<_>, Vec<_>) = children[dot + 1..].iter().copied().partition(is_annotation);
        parts.extend(self.annotations(&annotations));
        parts.extend(names.into_iter().flat_map(|child| self.type_parts(child)));
        vec![token("DOT", children[dot], parts)]
    }

    /// A dotted name: DOT for each dot, the last one outermost.
    pub fn name(&self, node: Node) -> Vec<Draft> {
        let children = kids(node);
        match children.as_slice() {
            [] => self.dotted_name((node.start_byte(), node.end_byte())),
            [scope, dot, name] if node.kind() == "scoped_identifier" => {
                let mut parts = self.name(*scope);
                parts.extend(self.name(*name));
                vec![token("DOT", *dot, parts)]
            }
            _ => self.unknown(),
        }
    }

    /// The name written in a span: the grammar reads some dotted names as one word (see
    /// `grammar::masked`), and the `super` of `Outer.super::name` as a name.
    fn dotted_name(&self, (start, end): (usize, usize)) -> Vec<Draft> {
        let mut parts: Vec<Draft> = Vec::new();
        let mut at = start;
        for word in self.file.text[start..end].split('.') {
            if word.contains(|c: char| c.is_whitespace() || c == '/') {
                return self.unknown();
            }
            let has_scope = !parts.is_empty();
            let kind = if word == "super" { "LITERAL_SUPER" } else { "IDENT" };
            parts.push(spanning(kind, (at, at + word.len()), Vec::new()));
            if has_scope {
                parts = vec![spanning("DOT", (at - 1, at), parts)];
            }
            at += word.len() + 1;
        }
        parts
    }

    /// The annotations between a type and its `...`, which the grammar does not see.
    pub fn spread_annotations(&self, from: usize) -> Vec<Draft> {
        let (written, _) = run_from(&self.file.text, from);
        if written.is_empty() {
            return Vec::new();
        }
        let annotations = written.into_iter().map(|annotation| {
            let mut parts = vec![spanning("AT", (annotation.start, annotation.start + 1), Vec::new())];
            parts.extend(self.dotted_name(annotation.name));
            group("ANNOTATION", parts)
        });
        vec![group("ANNOTATIONS", annotations.collect())]
    }

    pub fn dimensions(&self, node: Node) -> Vec<Draft> {
        let mut parts = Vec::new();
        let mut annotations = Vec::new();
        let mut open: Option<(Node, Vec<Draft>)> = None;
        for child in kids(node) {
            match (child.kind(), &mut open) {
                (_, None) if is_annotation(&child) => annotations.push(child),
                ("[", None) => {
                    parts.extend(self.annotations(&annotations));
                    annotations.clear();
                    open = Some((child, Vec::new()));
                }
                ("]", Some(_)) => {
                    if let Some((bracket, mut inside)) = open.take() {
                        inside.push(leaf("RBRACK", child));
                        parts.push(token("ARRAY_DECLARATOR", bracket, inside));
                    }
                }
                (_, Some((_, inside))) => inside.push(self.wrapped(child)),
                _ => return self.unknown(),
            }
        }
        parts
    }

    pub fn type_arguments(&self, node: Node) -> Draft {
        let arguments = kids(node).into_iter().map(|child| match child.kind() {
            "<" => leaf("GENERIC_START", child),
            ">" => leaf("GENERIC_END", child),
            "," => leaf("COMMA", child),
            "wildcard" => group("TYPE_ARGUMENT", self.wildcard(child)),
            _ => group("TYPE_ARGUMENT", self.type_parts(child)),
        });
        group("TYPE_ARGUMENTS", arguments.collect())
    }

    fn wildcard(&self, node: Node) -> Vec<Draft> {
        let children = kids(node);
        let annotations: Vec<_> = children.iter().copied().filter(is_annotation).collect();
        let mut parts = self.annotations(&annotations);
        let mut bound: Option<(&'static str, Node)> = None;
        for child in children.into_iter().filter(|child| !is_annotation(child)) {
            match (child.kind(), bound) {
                ("?", _) => parts.push(leaf("WILDCARD_TYPE", child)),
                ("extends", _) => bound = Some(("TYPE_UPPER_BOUNDS", child)),
                ("super", _) => bound = Some(("TYPE_LOWER_BOUNDS", child)),
                (_, Some((kind, word))) => parts.push(token(kind, word, self.type_parts(child))),
                _ => return self.unknown(),
            }
        }
        parts
    }

    pub fn type_parameters(&self, node: Node) -> Draft {
        let parameters = kids(node).into_iter().map(|child| match child.kind() {
            "<" => leaf("GENERIC_START", child),
            ">" => leaf("GENERIC_END", child),
            "," => leaf("COMMA", child),
            _ => group("TYPE_PARAMETER", self.type_parameter(child)),
        });
        group("TYPE_PARAMETERS", parameters.collect())
    }

    fn type_parameter(&self, node: Node) -> Vec<Draft> {
        let children = kids(node);
        let annotations: Vec<_> = children.iter().copied().filter(is_annotation).collect();
        let mut parts = self.annotations(&annotations);
        for child in children.into_iter().filter(|child| !is_annotation(child)) {
            if child.kind() == "type_bound" {
                parts.push(self.type_list(child, "TYPE_UPPER_BOUNDS"));
            } else {
                parts.extend(self.type_parts(child));
            }
        }
        parts
    }

    /// `extends A & B`, `implements A, B`, `throws A, B`, `permits A, B`: the word holds the types and separators.
    pub fn type_list(&self, node: Node, kind: &'static str) -> Draft {
        let mut children = kids(node);
        if let Some(list) = named(node, "type_list") {
            children.pop();
            children.extend(kids(list));
        }
        let mut parts = Vec::new();
        for child in &children[1..] {
            match child.kind() {
                "," => parts.push(leaf("COMMA", *child)),
                "&" => parts.push(leaf("TYPE_EXTENSION_AND", *child)),
                _ => parts.extend(self.type_parts(*child)),
            }
        }
        token(kind, children[0], parts)
    }
}
