use super::Reader;
use crate::java::types::expr::unwrap;
use tree_sitter::Node;

impl Reader<'_> {
    pub(super) fn fixed(&self, node: Node) -> bool {
        let node = unwrap(node);
        let object = node.child_by_field_name("object");
        match node.kind() {
            "identifier" | "this" => true,
            "field_access" => object.is_some_and(|held| self.fixed(held)),
            "method_invocation" => {
                let named = node
                    .child_by_field_name("name")
                    .is_some_and(|name| self.file.text_of(name).starts_with("get"));
                let bare = node
                    .child_by_field_name("arguments")
                    .is_some_and(|held| held.named_child_count() == 0);
                named && bare && object.is_none_or(|held| self.fixed(held))
            }
            _ => false,
        }
    }
}
