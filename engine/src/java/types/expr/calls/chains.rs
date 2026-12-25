//! Long chains of calls, as a builder writes them: every call stands inside the next one, so working the type out from
//! the outside goes one level deeper per call and would run into the depth limit.
use super::super::{Resolver, unwrap};
use crate::java::fields::Fields;
use tree_sitter::Node;

/// Chains up to this long are left to the plain way.
const SHORT: usize = 16;

impl Resolver<'_> {
    /// Types the receivers of a long chain from the first call on, so that each finds its own receiver known.
    pub(in crate::java::types::expr) fn type_long_chain(&self, expression: Node) {
        let mut chain = Vec::new();
        let mut link = expression;
        while let Some(object) = Some(link)
            .filter(|link| link.kind() == "method_invocation")
            .and_then(|link| link.field("object"))
        {
            link = unwrap(object);
            if self.cache.borrow().contains_key(&link.id()) {
                break;
            }
            chain.push(link);
        }
        if chain.len() <= SHORT {
            return;
        }
        for link in chain
            .into_iter()
            .rev()
            .filter(|link| link.kind() == "method_invocation")
        {
            if self.type_of(link).is_none() {
                return;
            }
        }
    }
}
