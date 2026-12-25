use crate::context::state::rust::expressions::READING;
use crate::context::state::rust::{base, children};
use crate::engine::source::{SourceFile, ancestor, parent, walk};
use std::collections::HashSet;
use tree_sitter::Node;

#[derive(Default)]
pub struct Touched {
    pub fields: HashSet<String>,
    pub names: HashSet<String>,
}

fn words(text: &str) -> impl Iterator<Item = String> {
    text.split(|letter: char| !(letter.is_alphanumeric() || letter == '_'))
        .map(str::to_string)
}

fn changeable(file: &SourceFile, node: Node) -> bool {
    let mut current = node;
    while let Some(holder) = parent(current) {
        let text = |node: Node| &file.text[node.byte_range()];
        match holder.kind() {
            "field_expression" => {
                let called = parent(holder).is_some_and(|it| it.child_by_field_name("function") == Some(holder));
                if called {
                    let method = holder.child_by_field_name("field").map_or("", text);
                    return !READING.contains(&method);
                }
            }
            "assignment_expression" | "compound_assignment_expr" => {
                return holder.child_by_field_name("left") == Some(current);
            }
            "reference_expression" => return children(holder).iter().any(|it| it.kind() == "mutable_specifier"),
            "match_expression" | "let_declaration" | "let_condition" => return text(holder).contains("ref mut "),
            "index_expression"
            | "parenthesized_expression"
            | "unary_expression"
            | "tuple_expression"
            | "try_expression"
            | "await_expression"
            | "array_expression"
            | "arguments"
            | "call_expression"
            | "field_initializer"
            | "field_initializer_list"
            | "struct_expression" => {}
            _ => return false,
        }
        current = holder;
    }
    false
}

impl Touched {
    fn node(&mut self, file: &SourceFile, node: Node) {
        let text = |node: Node| &file.text[node.byte_range()];
        match node.kind() {
            "field_expression" if changeable(file, node) => {
                self.fields
                    .extend(node.child_by_field_name("field").map(|it| text(it).to_string()));
            }
            "struct_expression" | "struct_pattern" => {
                let named = node
                    .child_by_field_name("name")
                    .or_else(|| node.child_by_field_name("type"));
                let named = named.map(|it| base(text(it)));
                let holder = ancestor(node, &["impl_item"]).and_then(|it| it.child_by_field_name("type"));
                let named = if named == Some("Self") {
                    holder.map(|it| base(text(it)))
                } else {
                    named
                };
                self.names.extend(named.map(str::to_string));
            }
            "macro_invocation" | "macro_definition" => {
                self.fields.extend(words(text(node)));
                self.names.extend(words(text(node)));
            }
            "call_expression" => {
                let called = node.child_by_field_name("function").map_or("", text);
                if ["swap", "replace", "take"]
                    .iter()
                    .any(|it| called.ends_with(&format!("mem::{it}")))
                {
                    self.names.extend(words(&file.text));
                }
            }
            _ => {}
        }
    }

    pub fn of(file: &SourceFile) -> Touched {
        Touched::within(file, file.tree.root_node())
    }

    pub fn within(file: &SourceFile, root: Node) -> Touched {
        let mut found = Touched::default();
        walk(root, |node| found.node(file, node));
        found
    }
}
