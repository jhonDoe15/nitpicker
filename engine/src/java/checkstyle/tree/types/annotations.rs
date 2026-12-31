use super::super::build::{Builder, Draft, group, is_annotation, kids, leaf, token};
use super::modifier;
use tree_sitter::Node;

impl Builder<'_> {
    /// The ANNOTATIONS token of a type, absent without annotations.
    pub fn annotations(&self, nodes: &[Node]) -> Vec<Draft> {
        if nodes.is_empty() {
            return Vec::new();
        }
        vec![group(
            "ANNOTATIONS",
            nodes.iter().map(|node| self.annotation(*node)).collect(),
        )]
    }

    pub fn annotation(&self, node: Node) -> Draft {
        let mut parts = Vec::new();
        for child in kids(node) {
            match child.kind() {
                "@" => parts.push(leaf("AT", child)),
                "annotation_argument_list" => parts.extend(kids(child).into_iter().map(|child| match child.kind() {
                    "(" => leaf("LPAREN", child),
                    ")" => leaf("RPAREN", child),
                    "," => leaf("COMMA", child),
                    "element_value_pair" => group("ANNOTATION_MEMBER_VALUE_PAIR", self.pair(child)),
                    _ => self.annotation_value(child),
                })),
                _ => parts.extend(self.name(child)),
            }
        }
        group("ANNOTATION", parts)
    }

    fn pair(&self, node: Node) -> Vec<Draft> {
        match kids(node).as_slice() {
            [key, equals, value] => {
                vec![
                    leaf("IDENT", *key),
                    leaf("ASSIGN", *equals),
                    self.annotation_value(*value),
                ]
            }
            _ => self.unknown(),
        }
    }

    pub fn annotation_value(&self, node: Node) -> Draft {
        if is_annotation(&node) {
            return self.annotation(node);
        }
        if node.kind() != "element_value_array_initializer" {
            return self.wrapped(node);
        }
        self.braced("ANNOTATION_ARRAY_INIT", node, |child| self.annotation_value(child))
    }

    pub fn braced(&self, kind: &'static str, node: Node, value: impl Fn(Node) -> Draft) -> Draft {
        let children = kids(node);
        let parts = children[1..].iter().map(|child| match child.kind() {
            "," => leaf("COMMA", *child),
            "}" => leaf("RCURLY", *child),
            _ => value(*child),
        });
        token(kind, children[0], parts.collect())
    }

    /// The modifiers and annotations before a declaration, in a token of the given kind.
    pub fn modifiers(&self, kind: &'static str, node: Option<Node>) -> Draft {
        let children = node.map(kids).unwrap_or_default();
        let mut parts = Vec::new();
        for child in children {
            if is_annotation(&child) {
                parts.push(self.annotation(child));
            } else if let Some(modifier) = modifier(child.kind()) {
                parts.push(leaf(modifier, child));
            } else {
                parts.extend(self.unknown());
            }
        }
        group(kind, parts)
    }
}
