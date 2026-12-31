mod variables;

use super::build::{Builder, Draft, group, is_annotation, kids, leaf, named, token};
use tree_sitter::Node;

impl Builder<'_> {
    pub fn unit(&self, node: Node) -> Draft {
        let parts = kids(node).into_iter().flat_map(|child| match child.kind() {
            ";" => vec![leaf("SEMI", child)],
            "package_declaration" => vec![self.package(child)],
            "import_declaration" | "module_import_declaration" => vec![self.import(child)],
            _ => self.declaration(child),
        });
        group("COMPILATION_UNIT", parts.collect())
    }

    fn package(&self, node: Node) -> Draft {
        let (annotations, rest): (Vec<_>, Vec<_>) = kids(node).into_iter().partition(is_annotation);
        let annotations = annotations.into_iter().map(|child| self.annotation(child)).collect();
        let mut parts = vec![group("ANNOTATIONS", annotations)];
        parts.extend(self.named_import(&rest[1..]));
        token("PACKAGE_DEF", rest[0], parts)
    }

    fn import(&self, node: Node) -> Draft {
        let children = kids(node);
        let (kind, word) = match children[1].kind() {
            "static" => ("STATIC_IMPORT", Some("LITERAL_STATIC")),
            "module" => ("MODULE_IMPORT", Some("LITERAL_MODULE")),
            _ => ("IMPORT", None),
        };
        let mut parts: Vec<Draft> = word.map(|word| leaf(word, children[1])).into_iter().collect();
        parts.extend(self.named_import(&children[1 + parts.len()..]));
        token(kind, children[0], parts)
    }

    fn named_import(&self, nodes: &[Node]) -> Vec<Draft> {
        match nodes {
            [name, semicolon] => {
                let mut parts = self.name(*name);
                parts.push(leaf("SEMI", *semicolon));
                parts
            }
            [name, dot, star, semicolon] => {
                let mut parts = self.name(*name);
                parts.push(leaf("STAR", *star));
                vec![token("DOT", *dot, parts), leaf("SEMI", *semicolon)]
            }
            _ => self.unknown(),
        }
    }

    pub fn declaration(&self, node: Node) -> Vec<Draft> {
        let kind = match node.kind() {
            "class_declaration" => "CLASS_DEF",
            "interface_declaration" => "INTERFACE_DEF",
            "annotation_type_declaration" => "ANNOTATION_DEF",
            "enum_declaration" => "ENUM_DEF",
            "record_declaration" => "RECORD_DEF",
            "field_declaration" | "constant_declaration" => return self.variables(node, true),
            "method_declaration" => "METHOD_DEF",
            "constructor_declaration" => "CTOR_DEF",
            "compact_constructor_declaration" => "COMPACT_CTOR_DEF",
            "annotation_type_element_declaration" => "ANNOTATION_FIELD_DEF",
            "static_initializer" => return self.initializer(node),
            "block" => return vec![group("INSTANCE_INIT", vec![self.block(node)])],
            ";" => return vec![leaf("SEMI", node)],
            _ => return self.unknown(),
        };
        vec![group(kind, self.parts(node))]
    }

    fn initializer(&self, node: Node) -> Vec<Draft> {
        match kids(node).as_slice() {
            [word, block] => vec![token("STATIC_INIT", *word, vec![self.block(*block)])],
            _ => self.unknown(),
        }
    }

    /// The tokens of a type, method, constructor or annotation element, in order.
    fn parts(&self, node: Node) -> Vec<Draft> {
        let mut parts = vec![self.modifiers("MODIFIERS", named(node, "modifiers"))];
        let is_record = node.kind() == "record_declaration";
        let mut annotations = Vec::new();
        let mut type_at = None;
        for child in kids(node) {
            let part = match child.kind() {
                "modifiers" => continue,
                _ if node.child_by_field_name("value") == Some(child) => continue,
                _ if is_annotation(&child) => {
                    annotations.push(child);
                    continue;
                }
                "class" => leaf("LITERAL_CLASS", child),
                "interface" => leaf("LITERAL_INTERFACE", child),
                "@interface" => {
                    let (start, end) = (child.start_byte(), child.end_byte());
                    parts.push(super::build::spanning("AT", (start, start + 1), Vec::new()));
                    super::build::spanning("LITERAL_INTERFACE", (end - "interface".len(), end), Vec::new())
                }
                "enum" => leaf("ENUM", child),
                "record" => leaf("LITERAL_RECORD", child),
                "identifier" => leaf("IDENT", child),
                "type_parameters" => self.type_parameters(child),
                "superclass" => self.type_list(child, "EXTENDS_CLAUSE"),
                "extends_interfaces" => self.type_list(child, "EXTENDS_CLAUSE"),
                "super_interfaces" => self.type_list(child, "IMPLEMENTS_CLAUSE"),
                "permits" => self.type_list(child, "PERMITS_CLAUSE"),
                "throws" => self.type_list(child, "LITERAL_THROWS"),
                "formal_parameters" => {
                    let kind = if is_record { "RECORD_COMPONENTS" } else { "PARAMETERS" };
                    parts.extend(self.parameters(child, kind));
                    continue;
                }
                "dimensions" => {
                    let dimensions = self.dimensions(child);
                    if let Some(at) = type_at {
                        let returned: &mut Draft = &mut parts[at];
                        returned.kids.extend(dimensions);
                    }
                    continue;
                }
                "(" => leaf("LPAREN", child),
                ")" => leaf("RPAREN", child),
                ";" => leaf("SEMI", child),
                "default" => {
                    let value = node
                        .child_by_field_name("value")
                        .map(|value| self.annotation_value(value));
                    token("LITERAL_DEFAULT", child, value.into_iter().collect())
                }
                "block" | "constructor_body" => self.block(child),
                "class_body" | "interface_body" | "enum_body" | "annotation_type_body" => self.body(child),
                _ if type_at.is_none() && node.child_by_field_name("type") == Some(child) => {
                    type_at = Some(parts.len());
                    let mut returned = self.annotations(&annotations);
                    returned.extend(self.type_parts(child));
                    group("TYPE", returned)
                }
                _ => return self.unknown(),
            };
            parts.push(part);
        }
        parts
    }

    /// `{ ... }` of a type.
    pub fn body(&self, node: Node) -> Draft {
        let mut parts = Vec::new();
        for child in kids(node) {
            match child.kind() {
                "{" => parts.push(leaf("LCURLY", child)),
                "}" => parts.push(leaf("RCURLY", child)),
                "," => parts.push(leaf("COMMA", child)),
                "enum_constant" => parts.push(group("ENUM_CONSTANT_DEF", self.constant(child))),
                "enum_body_declarations" => {
                    parts.extend(kids(child).into_iter().flat_map(|child| self.declaration(child)));
                }
                _ => parts.extend(self.declaration(child)),
            }
        }
        group("OBJBLOCK", parts)
    }

    fn constant(&self, node: Node) -> Vec<Draft> {
        let mut parts = vec![self.modifiers("ANNOTATIONS", named(node, "modifiers"))];
        for child in kids(node) {
            match child.kind() {
                "modifiers" => {}
                "argument_list" => {
                    let (open, mut inside) = self.arguments(child);
                    parts.push(leaf("LPAREN", open));
                    parts.append(&mut inside);
                }
                "class_body" => parts.push(self.body(child)),
                _ => parts.push(leaf("IDENT", child)),
            }
        }
        parts
    }

    pub fn constructor_call(&self, node: Node) -> Draft {
        let children = kids(node);
        let Some(at) = children.iter().position(|child| {
            matches!(child.kind(), "this" | "super") && child.next_sibling().is_some_and(|next| next.kind() != ".")
        }) else {
            self.unknown();
            return leaf("CTOR_CALL", node);
        };
        let mut parts = Vec::new();
        for (place, child) in children.iter().enumerate() {
            match child.kind() {
                _ if place == at => {}
                "." => parts.push(leaf("DOT", *child)),
                ";" => parts.push(leaf("SEMI", *child)),
                "type_arguments" => parts.push(self.type_arguments(*child)),
                "argument_list" => {
                    let (open, mut inside) = self.arguments(*child);
                    parts.push(leaf("LPAREN", open));
                    parts.append(&mut inside);
                }
                _ => parts.extend(self.expression(*child)),
            }
        }
        token(
            if children[at].kind() == "this" {
                "CTOR_CALL"
            } else {
                "SUPER_CTOR_CALL"
            },
            children[at],
            parts,
        )
    }
}
