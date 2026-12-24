use super::file::{Source, Stubs};
use tree_sitter::Node;

fn bare(name: &str) -> &str {
    name.strip_prefix("this.").unwrap_or(name)
}

impl<'a> Source<'a> {
    pub(super) fn stubs(&self, root: Node<'a>) -> Stubs<'a> {
        let mut found = Stubs::new();
        Self::walk(root, 0, &mut |node| {
            if node.kind() != "method_invocation" {
                return;
            }
            let name = self.field(node, "name");
            let Some(inner) = node.child_by_field_name("object") else {
                return;
            };
            if inner.kind() != "method_invocation" {
                return;
            }
            let given = self.arguments(inner);
            if matches!(name, "thenReturn" | "willReturn")
                && matches!(self.field(inner, "name"), "when" | "given")
                && let Some(call) = given.first()
                && call.kind() == "method_invocation"
            {
                let values = self.arguments(node).into_iter().map(|one| self.of(one));
                found
                    .entry((bare(self.field(*call, "object")), self.field(*call, "name")))
                    .or_default()
                    .extend(values);
            }
            if self.field(inner, "name") == "when"
                && let (Some(mock), Some(before)) =
                    (given.first(), inner.child_by_field_name("object"))
                && self.field(before, "name") == "doReturn"
            {
                let values = self.arguments(before).into_iter().map(|one| self.of(one));
                found
                    .entry((bare(self.of(*mock)), name))
                    .or_default()
                    .extend(values);
            }
        });
        found
    }
}
