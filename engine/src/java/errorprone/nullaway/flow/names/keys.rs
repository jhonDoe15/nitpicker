//! What names a map entry in an access path.
use super::super::super::{Flow, map_method};
use crate::engine::source::named_children;
use crate::java::flow::cfg::unwrap;
use crate::java::types::model::Type;
use tree_sitter::Node;

impl<'a, 't> Flow<'a, 't> {
    pub fn variable_map_read(&self, node: Node) -> bool {
        let given: Vec<Node> = node.child_by_field_name("arguments").map_or_default(named_children);
        let read = self
            .context
            .resolver
            .resolve_call(node)
            .is_some_and(|call| map_method(self.context.resolver, &call, "get", 1));
        read && given.first().is_some_and(|key| self.constant(*key).is_none())
    }

    pub fn constant(&self, node: Node) -> Option<String> {
        let node = unwrap(node);
        let kind = node.kind();
        if kind.ends_with("_literal") && kind != "null_literal" || kind == "true" || kind == "false" {
            return Some(self.text(node).to_string());
        }
        None
    }

    /// What names a map entry: a string or whole-number literal, such a literal boxed by `valueOf`, or a path.
    pub fn key(&mut self, node: Node) -> Option<String> {
        let plain = unwrap(node);
        match plain.kind() {
            "string_literal"
            | "decimal_integer_literal"
            | "hex_integer_literal"
            | "octal_integer_literal"
            | "binary_integer_literal" => Some(self.text(plain).to_string()),
            "method_invocation"
                if plain
                    .child_by_field_name("name")
                    .is_some_and(|name| self.text(name) == "valueOf") =>
            {
                let boxing = self
                    .context
                    .resolver
                    .resolve_call(plain)
                    .filter(|call| matches!(call.declaring.as_str(), "java.lang.Integer" | "java.lang.Long"));
                let given: Vec<Node> = plain.child_by_field_name("arguments").map_or_default(named_children);
                match (boxing, given.as_slice()) {
                    (Some(_), [only]) => self.key(*only),
                    _ if matches!(
                        self.context.resolver.resolve_call(plain),
                        Some(call) if call.declaring.starts_with("java.lang.") && call.method.is_static
                    ) =>
                    {
                        None
                    }
                    _ => self.name_of(node),
                }
            }
            "unary_expression" if self.text(plain).starts_with('-') => {
                let operand = plain.child_by_field_name("operand")?;
                matches!(
                    operand.kind(),
                    "decimal_integer_literal"
                        | "hex_integer_literal"
                        | "octal_integer_literal"
                        | "binary_integer_literal"
                )
                .then(|| self.text(plain).to_string())
            }
            // NullAway follows a boxed key only through `Integer.valueOf` and `Long.valueOf`.
            _ if matches!(
                self.context.resolver.type_of(plain),
                Some(Type::Primitive(kind)) if !matches!(kind, "int" | "long")
            ) =>
            {
                None
            }
            // NullAway keys a map read only by a literal, a boxed literal or an access path.
            "identifier" | "field_access" | "method_invocation" => self.name_of(node),
            _ => None,
        }
    }

    pub fn map_path(&mut self, call: Node, key: Node) -> Option<usize> {
        let key = self.key(key)?;
        let base = self.called_on(call)?;
        Some(self.path(format!("{base}.get[{key}]")))
    }
}
