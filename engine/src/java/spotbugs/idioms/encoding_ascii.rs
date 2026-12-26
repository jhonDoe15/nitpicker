//! The calls of DM_DEFAULT_ENCODING that answer the same under every ASCII-compatible default charset: the ones
//! `errorprone/DefaultCharset` leaves alone.
use super::super::Context;
use crate::engine::source::children;
use crate::java::errorprone;
use std::cell::OnceCell;
use tree_sitter::Node;

const NO_CHECKS: &[String] = &[];

pub struct AsciiBytes<'c, 'a> {
    context: &'c Context<'a>,
    checks: OnceCell<errorprone::Context<'a>>,
}

impl<'c, 'a> AsciiBytes<'c, 'a> {
    pub fn new(context: &'c Context<'a>) -> Self {
        Self {
            context,
            checks: OnceCell::new(),
        }
    }

    /// `getBytes()` on an ASCII constant.
    fn bytes(&self, node: Node) -> bool {
        let context = self.context;
        let get_bytes = |name: Node| context.text(name) == "getBytes";
        let named = node.kind() == "method_invocation" && node.child_by_field_name("name").is_some_and(get_bytes);
        let checks = || errorprone::Context::of(context.resolver, context.project, context.file, Some(NO_CHECKS));
        named && errorprone::is_ascii_constant_bytes(self.checks.get_or_init(checks), node)
    }

    /// Such a call, or a `String` built from its bytes.
    pub fn only(&self, node: Node) -> bool {
        let first = || {
            let list = node.child_by_field_name("arguments")?;
            children(list)
                .into_iter()
                .find(|part| part.is_named() && !part.kind().ends_with("comment"))
        };
        let built = node.kind() == "object_creation_expression";
        self.bytes(node) || built && first().is_some_and(|first| self.bytes(first))
    }
}
