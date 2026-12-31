mod declarations;
mod expressions;

use super::{Kind, Tree};
use crate::engine::source::{SourceFile, named_children};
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
        for child in named_children(node) {
            self.node(child);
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
            | "import_declaration"
            | "module_import_declaration" => {}
            _ if types(node) => self.tree.leaf(Kind::Type, node.byte_range()),
            _ if literal(node) => self.tree.leaf(Kind::Fixed, node.byte_range()),
            _ if self.declaration(node) || self.expression(node) => {}
            kind => {
                let labelled = usize::from(kind == "labeled_statement");
                let inner = named_children(node).into_iter().skip(labelled);
                match kind_of(node) {
                    Some(part) => self.within(part, node, |reader| inner.for_each(|child| reader.node(child))),
                    None => inner.for_each(|child| self.node(child)),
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
