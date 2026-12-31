use super::super::build::{Builder, Draft, group, is_annotation, kids, leaf, named, token};
use tree_sitter::Node;

impl Builder<'_> {
    /// `( ... )` of a declaration or a lambda.
    pub fn parameters(&self, node: Node, kind: &'static str) -> Vec<Draft> {
        let is_record = kind == "RECORD_COMPONENTS";
        let children = kids(node);
        let [open, list @ .., close] = children.as_slice() else {
            return self.unknown();
        };
        let parts = list.iter().map(|child| match child.kind() {
            "," => leaf("COMMA", *child),
            "identifier" | "underscore_pattern" => {
                let kids = vec![
                    group("MODIFIERS", Vec::new()),
                    group("TYPE", Vec::new()),
                    leaf("IDENT", *child),
                ];
                group("PARAMETER_DEF", kids)
            }
            _ if is_record => {
                // Checkstyle reads `record Name(int x[])` as a method, which the grammar does not.
                if child.child_by_field_name("dimensions").is_some() {
                    self.unknown();
                }
                let mut parts = self.declared(&kids(*child));
                parts[0].kind = "ANNOTATIONS";
                group("RECORD_COMPONENT_DEF", parts)
            }
            _ => group("PARAMETER_DEF", self.declared(&kids(*child))),
        });
        vec![
            leaf("LPAREN", *open),
            group(kind, parts.collect()),
            leaf("RPAREN", *close),
        ]
    }

    /// `modifiers type name`, the same for parameters, resources, loop variables and pattern variables.
    pub fn declared(&self, nodes: &[Node]) -> Vec<Draft> {
        let modifiers = nodes.iter().copied().find(|node| node.kind() == "modifiers");
        let mut parts = vec![self.modifiers("MODIFIERS", modifiers)];
        let mut type_parts = Vec::new();
        let mut rest = Vec::new();
        let mut annotations = Vec::new();
        let mut dot = None;
        for node in nodes {
            match node.kind() {
                "modifiers" => {}
                _ if is_annotation(node) => annotations.push(*node),
                "..." => {
                    type_parts.extend(self.annotations(&std::mem::take(&mut annotations)));
                    if let Some(before) = node.prev_sibling() {
                        type_parts.extend(self.spread_annotations(before.end_byte()));
                    }
                    rest.push(leaf("ELLIPSIS", *node));
                }
                "this" => match dot.take() {
                    Some(dot) => {
                        let outer = std::mem::take(&mut rest);
                        let receiver = outer.into_iter().chain([leaf("LITERAL_THIS", *node)]);
                        rest.push(token("DOT", dot, receiver.collect()));
                    }
                    None => rest.push(leaf("LITERAL_THIS", *node)),
                },
                "." => dot = Some(*node),
                "variable_declarator" => {
                    for child in kids(*node) {
                        match child.kind() {
                            "dimensions" => type_parts.extend(self.dimensions(child)),
                            _ => rest.push(leaf("IDENT", child)),
                        }
                    }
                }
                "dimensions" => type_parts.extend(self.dimensions(*node)),
                "identifier" | "underscore_pattern" if !type_parts.is_empty() => rest.push(leaf("IDENT", *node)),
                "catch_type" => {
                    for child in kids(*node) {
                        if child.kind() == "|" {
                            // Checkstyle's tree leaves out the annotations after a `|`.
                            self.leave_out(child.end_byte());
                            type_parts.push(leaf("BOR", child));
                        } else {
                            type_parts.extend(self.type_parts(child));
                        }
                    }
                }
                _ => {
                    type_parts.extend(self.annotations(&annotations));
                    annotations.clear();
                    type_parts.extend(self.type_parts(*node));
                }
            }
        }
        type_parts.extend(self.annotations(&annotations));
        parts.push(group("TYPE", type_parts));
        parts.append(&mut rest);
        parts
    }

    /// `int a = 1, b[];` as one VARIABLE_DEF for each name, each with the modifiers and type again. The semicolon of
    /// a field belongs to its first name.
    pub fn variables(&self, node: Node, is_field: bool) -> Vec<Draft> {
        let modifiers = named(node, "modifiers");
        let Some(declared) = node.child_by_field_name("type") else {
            return self.unknown();
        };
        let mut out: Vec<Draft> = Vec::new();
        for child in kids(node) {
            match child.kind() {
                "variable_declarator" => {
                    let mut kinds = self.type_parts(declared);
                    let mut rest = Vec::new();
                    let parts = kids(child);
                    for (at, part) in parts.iter().enumerate() {
                        match part.kind() {
                            "dimensions" => kinds.extend(self.dimensions(*part)),
                            "=" => {
                                let value = parts.get(at + 1).map(|value| self.wrapped(*value));
                                rest.push(token("ASSIGN", *part, value.into_iter().collect()));
                                break;
                            }
                            _ => rest.push(leaf("IDENT", *part)),
                        }
                    }
                    let mut kids = vec![self.modifiers("MODIFIERS", modifiers), group("TYPE", kinds)];
                    kids.append(&mut rest);
                    out.push(group("VARIABLE_DEF", kids));
                }
                "," => out.push(leaf("COMMA", child)),
                ";" if is_field => out[0].kids.push(leaf("SEMI", child)),
                ";" => out.push(leaf("SEMI", child)),
                _ => {}
            }
        }
        out
    }
}
