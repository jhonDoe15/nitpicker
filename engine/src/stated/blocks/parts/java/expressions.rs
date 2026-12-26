//! Reads the expressions and jumps of a Java file.
use super::{Kind, Reader};
use crate::engine::source::named_children;
use tree_sitter::Node;

impl Reader<'_> {
    /// Reads an expression, a jump or a case of a switch; false for any other node.
    pub fn expression(&mut self, node: Node) -> bool {
        match node.kind() {
            "field_access" => self.within(Kind::Member, node, |reader| {
                reader.fields(node, &["object"]);
                reader.named(node, "field", Kind::Property);
            }),
            "method_invocation" => self.call(node),
            "object_creation_expression" => self.creation(node),
            "binary_expression" => {
                let plain = ["+", "-", "*", "/", "==", "!=", "<", ">", "<=", ">="].contains(&self.operator(node));
                let kind = if plain { Kind::Compute } else { Kind::Logic };
                self.within(kind, node, |reader| reader.rest(node));
            }
            "unary_expression" => {
                let minus = self.operator(node) == "-";
                let kind = if minus { Kind::Minus } else { Kind::Unary };
                self.within(kind, node, |reader| reader.rest(node));
            }
            "assignment_expression" => {
                let plain = self.operator(node) == "=";
                let kind = if plain { Kind::Set } else { Kind::Change };
                self.within(kind, node, |reader| reader.fields(node, &["left", "right"]));
            }
            "switch_block_statement_group" => self.case(node, Kind::Case),
            "switch_rule" => self.case(node, Kind::Rule),
            "break_statement" => self.jump(node, Kind::Break),
            "continue_statement" => self.jump(node, Kind::Continue),
            "method_reference" => self.within(Kind::Other, node, |reader| {
                let target = named_children(node).into_iter().next();
                target.into_iter().for_each(|child| reader.node(child));
            }),
            "lambda_expression" => self.lambda(node),
            "instanceof_expression" => self.within(Kind::Logic, node, |reader| {
                reader.fields(node, &["left"]);
                reader.tree.open(Kind::Declaration, node.byte_range());
                reader.fields(node, &["right", "pattern"]);
                reader.named(node, "name", Kind::Binding);
                reader.tree.close();
            }),
            _ => return false,
        }
        true
    }

    fn creation(&mut self, node: Node) {
        self.within(Kind::New, node, |reader| {
            reader.fields(node, &["type"]);
            node.child_by_field_name("arguments")
                .into_iter()
                .for_each(|given| reader.rest(given));
            let bodies = named_children(node)
                .into_iter()
                .filter(|child| child.kind() == "class_body");
            for body in bodies {
                reader.within(Kind::Class, body, |reader| reader.rest(body));
            }
        });
    }

    /// A jump without a label keeps its own kind.
    fn jump(&mut self, node: Node, plain: Kind) {
        let labelled = node.named_child_count() > 0;
        let kind = if labelled { Kind::Jump } else { plain };
        self.tree.leaf(kind, node.byte_range());
    }

    fn lambda(&mut self, node: Node) {
        self.within(Kind::Function, node, |reader| {
            match node.child_by_field_name("parameters") {
                Some(single) if single.kind() == "identifier" => reader.within(Kind::Parameters, single, |reader| {
                    reader.tree.leaf(Kind::Binding, single.byte_range());
                }),
                Some(several) => reader.node(several),
                None => {}
            }
            reader.fields(node, &["body"]);
        });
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
}
