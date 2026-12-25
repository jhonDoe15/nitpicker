//! What the batch suggestions ask the compiler about a node: whether every union member has some flags, whether
//! it is an array, and the text of a type as the suggestion prints it.
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::server::Type;
use crate::typescript::types::tables::type_flags;
use serde_json::json;

const NO_TRUNCATION: u32 = 1;
const MAX_TYPE_TEXT: usize = 160;

impl Types {
    /// The members of a union, or the type itself (an intersection stays one member).
    pub(crate) fn batch_members(&mut self, kind: &Type) -> Vec<Type> {
        if kind.flags & type_flags::UNION == 0 {
            vec![kind.clone()]
        } else {
            self.parts(kind).to_vec()
        }
    }

    /// `hasOnlyTypeFlags`: every member of the node's type has one of the flags.
    pub(crate) fn has_only_type_flags(&mut self, node: Node, flags: u32) -> bool {
        let Some(found) = self.type_at(node.start(), node.end()) else {
            return false;
        };
        self.batch_members(&found)
            .iter()
            .all(|member| member.flags & flags != 0)
    }

    /// `hasArrayType(...) === 'yes'`: every member of the node's non-nullable type is an array or a tuple.
    pub(crate) fn has_array_type(&mut self, node: Node) -> bool {
        let Some(found) = self.type_at(node.start(), node.end()) else {
            return false;
        };
        let Some(kind) = self.non_nullable(&found) else {
            return false;
        };
        self.batch_members(&kind)
            .iter()
            .all(|member| self.is_array_type(member) || self.is_tuple_type(member))
    }

    /// `printedType`: `typeToString` with no truncation where `location` is, unless the text names an import,
    /// elides, runs long or is `any`.
    pub(crate) fn printed_type(&mut self, kind: &Type, location: &str) -> Option<String> {
        let found: Result<String, String> = self.session.ask(
            "typeToString",
            json!({ "type": kind.id, "location": location, "flags": NO_TRUNCATION }),
        );
        let text = self.answered(found);
        let printable =
            !text.contains("import(") && !text.contains("...") && text.encode_utf16().count() <= MAX_TYPE_TEXT;
        (printable && text != "any" && self.refused.is_none()).then_some(text)
    }
}
