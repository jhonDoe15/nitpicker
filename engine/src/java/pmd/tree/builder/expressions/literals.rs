//! Literals.
use super::super::{Builder, count, flag, text};
use crate::java::pmd::tree::Value;
use crate::java::pmd::tree::text::unicode_unescaped;
use crate::java::types::constant;
use crate::java::types::expr::literal_text;
use tree_sitter::Node;

impl<'t> Builder<'_, 't> {
    /// The literal a node is; nothing when it is another expression.
    pub fn literal(&mut self, parent: u32, node: Node<'t>) -> Option<u32> {
        let id = match node.kind() {
            "decimal_integer_literal"
            | "hex_integer_literal"
            | "octal_integer_literal"
            | "binary_integer_literal"
            | "decimal_floating_point_literal"
            | "hex_floating_point_literal" => self.number(parent, node),
            "string_literal" => self.string(parent, node),
            "character_literal" => {
                let id = self.at(parent, "CharLiteral", node);
                self.set(id, "Image", text(&unicode_unescaped(self.text(node))));
                id
            }
            "true" | "false" => {
                let id = self.at(parent, "BooleanLiteral", node);
                self.set(id, "True", flag(node.kind() == "true"));
                id
            }
            "null_literal" => return Some(self.at(parent, "NullLiteral", node)),
            _ => return None,
        };
        self.set(id, "CompileTimeConstant", flag(true));
        Some(id)
    }

    fn string(&mut self, parent: u32, node: Node<'t>) -> u32 {
        let id = self.at(parent, "StringLiteral", node);
        let image = self.text(node);
        let value = literal_text(self.file, node).unwrap_or_default();
        self.set(id, "Image", text(&unicode_unescaped(image)));
        self.set(id, "Length", count(value.encode_utf16().count()));
        self.set(id, "Empty", flag(value.is_empty()));
        self.set(id, "TextBlock", flag(image.starts_with("\"\"\"")));
        self.set(id, "ConstValue", text(&value));
        id
    }

    fn number(&mut self, parent: u32, node: Node<'t>) -> u32 {
        let id = self.at(parent, "NumericLiteral", node);
        let image = self.text(node);
        let parsed = constant::literal(image, !node.kind().contains("floating"));
        self.set(id, "Image", text(image));
        self.set_flags(
            id,
            &[
                ("IntLiteral", parsed.integral && !parsed.long),
                ("LongLiteral", parsed.long),
                ("FloatLiteral", parsed.float),
                ("DoubleLiteral", !parsed.integral && !parsed.float),
            ],
        );
        self.set(id, "ValueAsInt", Value::Whole(i64::from(parsed.whole as i32)));
        self.set(id, "ValueAsLong", Value::Whole(parsed.whole));
        self.set(id, "ValueAsDouble", Value::Real(parsed.real));
        id
    }
}
