use super::{Kind, Tree};
use crate::engine::source::{SourceFile, children, named_children};
use tree_sitter::Node;

struct Reader<'f> {
    file: &'f SourceFile,
    tree: Tree,
}

fn kind_of(node: Node) -> Option<Kind> {
    Some(match node.kind() {
        "this" => Kind::This,
        "super" => Kind::Super,
        "array_access" => Kind::Index,
        "explicit_constructor_invocation" => Kind::Call,
        "parenthesized_expression" => Kind::Wrapped,
        "ternary_expression" => Kind::Logic,
        "update_expression" => Kind::Update,
        "array_initializer" => Kind::List,
        "formal_parameters" => Kind::Parameters,
        "field_declaration" | "local_variable_declaration" | "constant_declaration" => Kind::Declaration,
        "expression_statement" => Kind::Expression,
        "return_statement" => Kind::Return,
        "throw_statement" => Kind::Throw,
        "if_statement" => Kind::If,
        "for_statement" | "while_statement" | "do_statement" => Kind::Loop,
        "switch_expression" => Kind::Switch,
        "try_statement" | "try_with_resources_statement" => Kind::Try,
        "catch_clause" => Kind::Catch,
        "finally_clause" => Kind::Finally,
        "block" | "constructor_body" => Kind::Block,
        "synchronized_statement" | "labeled_statement" => Kind::Held,
        "yield_statement" => Kind::Jump,
        "assert_statement"
        | "cast_expression"
        | "array_creation_expression"
        | "template_expression"
        | "resource_specification" => Kind::Other,
        _ => return None,
    })
}

fn types(node: Node) -> bool {
    matches!(
        node.kind(),
        "type_identifier"
            | "scoped_type_identifier"
            | "generic_type"
            | "array_type"
            | "integral_type"
            | "floating_point_type"
            | "boolean_type"
            | "void_type"
            | "annotated_type"
            | "catch_type"
            | "type_arguments"
            | "superclass"
            | "super_interfaces"
            | "extends_interfaces"
            | "permits"
            | "throws"
    )
}

fn literal(node: Node) -> bool {
    let kind = node.kind();
    kind.ends_with("_literal") || matches!(kind, "true" | "false")
}

impl Reader<'_> {
    fn within(&mut self, kind: Kind, node: Node, read: impl FnOnce(&mut Self)) {
        self.tree.open(kind, node.byte_range());
        read(self);
        self.tree.close();
    }

    fn fields(&mut self, node: Node, names: &[&str]) {
        names
            .iter()
            .filter_map(|name| node.child_by_field_name(name))
            .for_each(|child| self.node(child));
    }

    fn named(&mut self, node: Node, field: &str, kind: Kind) {
        if let Some(name) = node.child_by_field_name(field) {
            self.tree.leaf(kind, name.byte_range());
        }
    }

    fn rest(&mut self, node: Node) {
        named_children(node).into_iter().for_each(|child| self.node(child));
    }

    fn call(&mut self, node: Node) {
        self.within(Kind::Call, node, |reader| {
            if let Some(object) = node.child_by_field_name("object") {
                reader.tree.open(Kind::Member, object.start_byte()..object.end_byte());
                reader.node(object);
                reader.named(node, "name", Kind::Property);
                reader.tree.close();
            } else {
                reader.named(node, "name", Kind::Property);
            }
            reader.fields(node, &["type_arguments"]);
            node.child_by_field_name("arguments")
                .into_iter()
                .for_each(|given| reader.rest(given));
        });
    }

    fn operator(&self, node: Node) -> &str {
        node.child_by_field_name("operator")
            .map_or("", |operator| self.file.text_of(operator))
    }

    fn type_declaration(&mut self, node: Node) {
        self.within(Kind::Class, node, |reader| {
            reader.named(node, "name", Kind::Declared);
            reader.fields(node, &["type_parameters"]);
            for parameter in node
                .child_by_field_name("parameters")
                .map(named_children)
                .unwrap_or_default()
            {
                reader.node(parameter);
            }
            node.child_by_field_name("body")
                .into_iter()
                .for_each(|body| reader.rest(body));
        });
    }

    fn case(&mut self, node: Node, own: Kind) {
        let parts = named_children(node);
        let labels = parts.iter().filter(|part| part.kind() == "switch_label");
        let default = labels
            .into_iter()
            .any(|label| self.file.text_of(*label).starts_with("default"));
        if default && own == Kind::Rule {
            self.tree.leaf(Kind::Default, node.start_byte()..node.start_byte());
        }
        let kind = if default && own == Kind::Case {
            Kind::Default
        } else {
            own
        };
        self.within(kind, node, |reader| {
            for part in parts {
                if part.kind() != "switch_label" {
                    reader.node(part);
                    continue;
                }
                let constants = named_children(part);
                reader.within(Kind::Test, part, |reader| {
                    let written = constants.into_iter().filter(|constant| constant.kind() != "identifier");
                    written.for_each(|constant| reader.node(constant));
                });
            }
        });
    }

    fn binding(&mut self, node: Node) {
        for child in children(node) {
            match child.kind() {
                "identifier" => self.tree.leaf(Kind::Binding, child.byte_range()),
                _ if child.is_named() => self.node(child),
                _ => {}
            }
        }
    }

    fn node(&mut self, node: Node) {
        match node.kind() {
            "identifier" => self.tree.leaf(Kind::Name, node.byte_range()),
            "marker_annotation"
            | "annotation"
            | "dimensions"
            | "modifiers"
            | "line_comment"
            | "block_comment"
            | "package_declaration"
            | "import_declaration" => {}
            _ if types(node) => self.tree.leaf(Kind::Type, node.byte_range()),
            _ if literal(node) => self.tree.leaf(Kind::Fixed, node.byte_range()),
            "field_access" => self.within(Kind::Member, node, |reader| {
                reader.fields(node, &["object"]);
                reader.named(node, "field", Kind::Property);
            }),
            "method_invocation" => self.call(node),
            "object_creation_expression" => self.within(Kind::New, node, |reader| {
                reader.fields(node, &["type"]);
                node.child_by_field_name("arguments")
                    .into_iter()
                    .for_each(|given| reader.rest(given));
                for body in named_children(node)
                    .into_iter()
                    .filter(|child| child.kind() == "class_body")
                {
                    reader.within(Kind::Class, body, |reader| reader.rest(body));
                }
            }),
            "class_declaration"
            | "interface_declaration"
            | "enum_declaration"
            | "record_declaration"
            | "annotation_type_declaration" => self.type_declaration(node),
            "type_parameter" => {
                let name = named_children(node)
                    .into_iter()
                    .find(|child| child.kind() == "type_identifier");
                name.into_iter()
                    .for_each(|name| self.tree.leaf(Kind::Declared, name.byte_range()));
            }
            "enum_constant" => self.within(Kind::Other, node, |reader| reader.fields(node, &["arguments", "body"])),
            "binary_expression" => {
                let plain = ["+", "-", "*", "/", "==", "!=", "<", ">", "<=", ">="].contains(&self.operator(node));
                let kind = if plain { Kind::Compute } else { Kind::Logic };
                self.within(kind, node, |reader| reader.rest(node));
            }
            "unary_expression" => {
                let kind = if self.operator(node) == "-" {
                    Kind::Minus
                } else {
                    Kind::Unary
                };
                self.within(kind, node, |reader| reader.rest(node));
            }
            "assignment_expression" => {
                let kind = if self.operator(node) == "=" {
                    Kind::Set
                } else {
                    Kind::Change
                };
                self.within(kind, node, |reader| reader.fields(node, &["left", "right"]));
            }
            "switch_block_statement_group" => self.case(node, Kind::Case),
            "switch_rule" => self.case(node, Kind::Rule),
            "break_statement" | "continue_statement" => {
                let plain = if node.kind() == "break_statement" {
                    Kind::Break
                } else {
                    Kind::Continue
                };
                let kind = if node.named_child_count() == 0 {
                    plain
                } else {
                    Kind::Jump
                };
                self.tree.leaf(kind, node.byte_range());
            }
            "method_reference" => self.within(Kind::Other, node, |reader| {
                named_children(node)
                    .into_iter()
                    .take(1)
                    .for_each(|child| reader.node(child));
            }),
            "lambda_expression" => self.within(Kind::Function, node, |reader| {
                match node.child_by_field_name("parameters") {
                    Some(single) if single.kind() == "identifier" => {
                        reader.within(Kind::Parameters, single, |reader| {
                            reader.tree.leaf(Kind::Binding, single.byte_range());
                        });
                    }
                    Some(several) => reader.node(several),
                    None => {}
                }
                reader.fields(node, &["body"]);
            }),
            "variable_declarator" => self.within(Kind::Declarator, node, |reader| {
                reader.named(node, "name", Kind::Binding);
                reader.fields(node, &["value"]);
            }),
            "enhanced_for_statement" => self.within(Kind::Loop, node, |reader| {
                reader.fields(node, &["type"]);
                reader.named(node, "name", Kind::Binding);
                reader.fields(node, &["value", "body"]);
            }),
            "resource" => self.within(Kind::Declaration, node, |reader| {
                reader.fields(node, &["type"]);
                reader.named(node, "name", Kind::Binding);
                if node.child_by_field_name("name").is_some() {
                    reader.fields(node, &["value"]);
                } else {
                    reader.rest(node);
                }
            }),
            "instanceof_expression" => self.within(Kind::Logic, node, |reader| {
                reader.fields(node, &["left"]);
                reader.tree.open(Kind::Declaration, node.byte_range());
                reader.fields(node, &["right", "pattern"]);
                reader.named(node, "name", Kind::Binding);
                reader.tree.close();
            }),
            "inferred_parameters" => self.within(Kind::Parameters, node, |reader| reader.binding(node)),
            "formal_parameter"
            | "spread_parameter"
            | "catch_formal_parameter"
            | "type_pattern"
            | "record_pattern"
            | "record_pattern_component" => self.within(Kind::Declaration, node, |reader| reader.binding(node)),
            "method_declaration" | "constructor_declaration" | "compact_constructor_declaration" => {
                self.within(Kind::Function, node, |reader| {
                    reader.named(node, "name", Kind::Property);
                    reader.fields(node, &["type_parameters", "parameters", "body"]);
                });
            }
            kind => {
                let labelled = usize::from(kind == "labeled_statement");
                let inner: Vec<Node> = named_children(node).into_iter().skip(labelled).collect();
                match kind_of(node) {
                    Some(part) => self.within(part, node, |reader| {
                        inner.into_iter().for_each(|child| reader.node(child));
                    }),
                    None => inner.into_iter().for_each(|child| self.node(child)),
                }
            }
        }
    }
}

pub fn read(file: &SourceFile) -> Tree {
    let mut reader = Reader {
        file,
        tree: Tree::default(),
    };
    reader.node(file.tree.root_node());
    reader.tree
}
