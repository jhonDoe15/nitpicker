//! The strings an argument of a matcher or an access call stands for: literals, concatenations, arrays and the
//! constants of the same file.
use crate::engine::source::{SourceFile, named_children, parent, walk};
use crate::java::helpers::has_modifier;
use std::collections::HashMap;
use tree_sitter::Node;

const MAX_DEPTH: usize = 6;

pub struct Constants<'t>(HashMap<&'t str, Option<Node<'t>>>);

impl<'t> Constants<'t> {
    pub fn of(file: &'t SourceFile) -> Constants<'t> {
        let mut found: HashMap<&str, Option<Node>> = HashMap::new();
        walk(file.tree.root_node(), |node| {
            let local = node.kind() == "formal_parameter"
                || node.kind() == "variable_declarator"
                    && parent(node).is_some_and(|above| above.kind() == "local_variable_declaration");
            if let Some(name) = node.child_by_field_name("name").filter(|_| local) {
                found.insert(&file.text[name.byte_range()], None);
            }
            if node.kind() != "field_declaration" || !is_constant(node) {
                return;
            }
            let mut cursor = node.walk();
            for declarator in node.children_by_field_name("declarator", &mut cursor) {
                let (Some(name), Some(value)) = (
                    declarator.child_by_field_name("name"),
                    declarator.child_by_field_name("value"),
                ) else {
                    continue;
                };
                found
                    .entry(&file.text[name.byte_range()])
                    .and_modify(|known| *known = None)
                    .or_insert(Some(value));
            }
        });
        Constants(found)
    }

    pub fn strings(&self, file: &SourceFile, node: Node<'t>) -> Option<Vec<String>> {
        self.read(file, node, 0)
    }

    fn read(&self, file: &SourceFile, node: Node<'t>, depth: usize) -> Option<Vec<String>> {
        if depth > MAX_DEPTH {
            return None;
        }
        match node.kind() {
            "string_literal" => {
                let text = file.text_of(node);
                let inside = text.strip_prefix('"')?.strip_suffix('"')?;
                (!inside.contains('\\') && !text.starts_with("\"\"\"")).then(|| vec![inside.to_string()])
            }
            "identifier" => self.read(file, self.0.get(file.text_of(node)).copied().flatten()?, depth + 1),
            "binary_expression" => {
                let left = self.one(file, node.child_by_field_name("left")?, depth)?;
                let right = self.one(file, node.child_by_field_name("right")?, depth)?;
                (node.child_by_field_name("operator")?.kind() == "+").then(|| vec![left + &right])
            }
            "array_creation_expression" => self.read(file, node.child_by_field_name("value")?, depth + 1),
            "array_initializer" => {
                let mut all = Vec::new();
                for element in named_children(node)
                    .into_iter()
                    .filter(|element| !element.kind().ends_with("comment"))
                {
                    all.extend(self.read(file, element, depth + 1)?);
                }
                Some(all)
            }
            _ => None,
        }
    }

    fn one(&self, file: &SourceFile, node: Node<'t>, depth: usize) -> Option<String> {
        let mut found = self.read(file, node, depth + 1)?;
        (found.len() == 1).then(|| found.remove(0))
    }
}

fn is_constant(field: Node) -> bool {
    has_modifier(field, "final") && has_modifier(field, "static")
}
