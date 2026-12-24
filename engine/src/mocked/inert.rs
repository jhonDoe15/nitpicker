use super::file::{Source, children};
use std::collections::HashSet;
use tree_sitter::Node;

const MATCHERS: [&str; 6] = ["any", "anyString", "anyLong", "anyInt", "eq", "isNull"];

impl<'a> Source<'a> {
    pub(super) fn inert(&self, node: Node<'a>) -> bool {
        match node.kind() {
            "identifier" | "class_literal" | "true" | "false" => true,
            "field_access" => self.constant(node),
            "object_creation_expression" => {
                !children(node)
                    .iter()
                    .any(|part| part.kind() == "class_body")
                    && self.arguments(node).into_iter().all(|one| self.inert(one))
            }
            "method_invocation" => {
                MATCHERS.contains(&self.field(node, "name"))
                    && matches!(
                        self.field(node, "object"),
                        "" | "Mockito" | "ArgumentMatchers"
                    )
            }
            kind => kind.ends_with("_literal"),
        }
    }

    fn inert_arguments(&self, call: Node<'a>) -> bool {
        self.arguments(call).into_iter().all(|one| self.inert(one))
    }

    fn stubbing(&self, call: Node<'a>) -> bool {
        let Some(before) = call.child_by_field_name("object") else {
            return false;
        };
        if before.kind() != "method_invocation" {
            return false;
        }
        let returned = matches!(self.field(call, "name"), "thenReturn" | "willReturn")
            && matches!(self.field(before, "name"), "when" | "given")
            && self.inert_arguments(call);
        let done = self.field(before, "name") == "when"
            && before.child_by_field_name("object").is_some_and(|first| {
                self.field(first, "name") == "doReturn" && self.inert_arguments(first)
            });
        returned || done
    }

    fn step(
        &self,
        call: Node<'a>,
        owned: &HashSet<&'a str>,
        built: &HashSet<&'a str>,
        checked: &HashSet<usize>,
    ) -> bool {
        if checked.contains(&call.id()) || self.stubbing(call) {
            return true;
        }
        let object = self.field(call, "object");
        let object = object.strip_prefix("this.").unwrap_or(object);
        let name = self.field(call, "name");
        let harmless = !built.contains(object)
            || ["set", "add", "put"]
                .iter()
                .any(|verb| name.starts_with(verb));
        owned.contains(object) && harmless && self.inert_arguments(call)
    }

    pub(super) fn understood(
        &self,
        body: Node<'a>,
        owned: &HashSet<&'a str>,
        built: &HashSet<&'a str>,
        checked: &HashSet<usize>,
    ) -> bool {
        children(body)
            .into_iter()
            .all(|statement| match statement.kind() {
                "line_comment" | "block_comment" => true,
                "local_variable_declaration" => children(statement)
                    .into_iter()
                    .filter_map(|part| part.child_by_field_name("value"))
                    .all(|value| {
                        self.inert(value)
                            || value.kind() == "method_invocation"
                                && (self.creates_mock(value)
                                    || self.step(value, owned, built, checked))
                    }),
                "expression_statement" => children(statement).into_iter().all(|call| {
                    call.kind() == "method_invocation" && self.step(call, owned, built, checked)
                }),
                _ => false,
            })
    }

    pub(super) fn hands_out(
        &self,
        root: Node<'a>,
        mocks: &HashSet<&'a str>,
        injected: &[&'a str],
    ) -> bool {
        let mut found = false;
        Self::walk(root, 0, &mut |node| {
            if node.kind() != "method_invocation" {
                return;
            }
            let name = self.field(node, "name");
            let object = self.field(node, "object");
            let stubbed = ["thenReturn", "willReturn", "thenThrow"].contains(&name);
            found |= stubbed
                && !node
                    .child_by_field_name("object")
                    .is_some_and(|before| matches!(self.field(before, "name"), "when" | "given"));
            let known = stubbed
                || object == "Mockito"
                || injected.contains(&object)
                || [
                    "when",
                    "given",
                    "verify",
                    "reset",
                    "verifyNoInteractions",
                    "doReturn",
                ]
                .contains(&name)
                || name.starts_with("assert");
            found |= !known
                && self
                    .arguments(node)
                    .iter()
                    .any(|one| mocks.contains(self.of(*one)));
        });
        found
    }
}
