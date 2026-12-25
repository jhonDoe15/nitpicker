//! The types the reader accepts for an operand. A type that is not known is accepted nowhere.
use super::Reader;
use crate::typescript::rules::support::view::Node;
use crate::typescript::types::tables::type_flags;

const TEXT: u32 = type_flags::STRING_LIKE;
const NUMBER: u32 = type_flags::NUMBER_LIKE;
const PRIMITIVE: u32 =
    TEXT | NUMBER | type_flags::BOOLEAN_LIKE | type_flags::BIG_INT_LIKE | type_flags::UNDEFINED | type_flags::NULL;

impl Reader<'_> {
    fn has_only(&self, node: Node, flags: u32) -> bool {
        let mut types = self.facts.types.borrow_mut();
        let Some(kind) = types.type_at(node.start(), node.end()) else {
            return false;
        };
        types.parts(&kind).iter().all(|part| part.flags & flags != 0)
    }

    pub(super) fn is_text(&self, node: Node) -> bool {
        self.has_only(node, TEXT)
    }

    pub(super) fn is_number(&self, node: Node) -> bool {
        self.has_only(node, NUMBER)
    }

    pub(super) fn is_primitive(&self, node: Node) -> bool {
        self.has_only(node, PRIMITIVE)
    }
}
