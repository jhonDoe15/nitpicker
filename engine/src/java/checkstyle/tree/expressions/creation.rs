use super::super::build::{Builder, Draft, is_annotation, kids, leaf, token};
use tree_sitter::Node;

impl Builder<'_> {
    pub fn reference(&self, node: Node) -> Vec<Draft> {
        let children = kids(node);
        let Some(colons) = children.iter().position(|child| child.kind() == "::") else {
            return self.unknown();
        };
        let mut parts = match &children[..colons] {
            [object] if object.kind().ends_with("_type") || object.kind() == "scoped_type_identifier" => {
                self.type_parts(*object)
            }
            object => self.dotted(object),
        };
        for child in &children[colons + 1..] {
            parts.push(match child.kind() {
                "new" => leaf("LITERAL_NEW", *child),
                "type_arguments" => self.type_arguments(*child),
                _ => leaf("IDENT", *child),
            });
        }
        vec![token("METHOD_REF", children[colons], parts)]
    }

    pub fn creation(&self, node: Node) -> Vec<Draft> {
        let children = kids(node);
        let Some(new) = children.iter().position(|child| child.kind() == "new") else {
            return self.unknown();
        };
        let mut parts = Vec::new();
        let mut annotations = Vec::new();
        for child in &children[new + 1..] {
            match child.kind() {
                _ if is_annotation(child) => annotations.push(*child),
                "type_arguments" => parts.push(self.type_arguments(*child)),
                "argument_list" => {
                    let (open, mut inside) = self.arguments(*child);
                    parts.push(leaf("LPAREN", open));
                    parts.append(&mut inside);
                }
                "class_body" => parts.push(self.body(*child)),
                _ => {
                    parts.extend(self.annotations(&annotations));
                    parts.extend(self.type_parts(*child));
                }
            }
        }
        let created = token("LITERAL_NEW", children[new], parts);
        match &children[..new] {
            [] => vec![created],
            [outer, dot] => {
                let mut parts = self.expression(*outer);
                parts.push(created);
                vec![token("DOT", *dot, parts)]
            }
            _ => self.unknown(),
        }
    }

    pub fn array_creation(&self, node: Node) -> Draft {
        let children = kids(node);
        let mut parts = Vec::new();
        let annotations: Vec<_> = children.iter().copied().filter(is_annotation).collect();
        parts.extend(self.annotations(&annotations));
        for child in children[1..].iter().filter(|child| !is_annotation(child)) {
            match child.kind() {
                "dimensions" | "dimensions_expr" => parts.extend(self.dimensions(*child)),
                "array_initializer" => parts.push(self.array_initializer(*child)),
                _ => parts.extend(self.type_parts(*child)),
            }
        }
        token("LITERAL_NEW", children[0], parts)
    }

    pub fn lambda(&self, node: Node) -> Draft {
        let children = kids(node);
        let [parameters, arrow, body] = children.as_slice() else {
            self.unknown();
            return leaf("LAMBDA", node);
        };
        let mut parts = match parameters.kind() {
            "identifier" | "underscore_pattern" => vec![leaf("IDENT", *parameters)],
            _ => self.parameters(*parameters, "PARAMETERS"),
        };
        parts.push(if body.kind() == "block" {
            self.block(*body)
        } else {
            self.wrapped(*body)
        });
        token("LAMBDA", *arrow, parts)
    }
}
