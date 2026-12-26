//! What a value can hold, asked by rules that also answer without types: whether it is text, a number or one of a
//! few fixed texts, and the names its type goes by. Every question answers `None` or "unknown" without types.
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::server::Type;
use crate::typescript::types::tables::{symbol_flags, type_flags};

pub mod calls;
pub mod shapes;
mod signals;

/// Numbers, booleans and big integers, whose text holds no character a text format gives a meaning.
const NUMERIC: u32 = type_flags::NUMBER_LIKE | type_flags::BOOLEAN_LIKE | type_flags::BIG_INT_LIKE;

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum ValueKind {
    Text,
    Literals,
    Number,
    #[default]
    Unknown,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum ListKind {
    Tuple,
    Array,
}

impl ValueKind {
    /// Whether every text the value can become is known to be plain: a number, or a text written in the code.
    pub fn is_fixed(self) -> bool {
        matches!(self, ValueKind::Literals | ValueKind::Number)
    }
}

fn literal_text(kind: &Type) -> Option<&str> {
    if kind.flags & type_flags::STRING_LITERAL == 0 {
        None
    } else {
        kind.value.as_ref().and_then(|value| value.as_str())
    }
}

fn is_numeric(kind: &Type) -> bool {
    kind.flags & NUMERIC != 0
}

impl Types {
    pub fn value_kind(&mut self, node: Node) -> ValueKind {
        let Some(members) = self.members_at(node.start(), node.end()) else {
            return ValueKind::Unknown;
        };
        let every = |flags: u32| members.iter().all(|member| member.flags & flags != 0);
        if every(type_flags::STRING_LITERAL) {
            ValueKind::Literals
        } else if every(NUMERIC) {
            ValueKind::Number
        } else if every(type_flags::STRING_LIKE) {
            ValueKind::Text
        } else {
            ValueKind::Unknown
        }
    }

    /// Whether the value is numeric, or one of a few fixed texts that all pass the test.
    pub fn is_numeric_or(&mut self, node: Node, passes: impl Fn(&str) -> bool) -> bool {
        let members = self.members_at(node.start(), node.end()).unwrap_or_default();
        !members.is_empty()
            && members
                .iter()
                .all(|member| is_numeric(member) || literal_text(member).is_some_and(&passes))
    }

    /// Whether the value, when it is there, is text; `None` when its type is `any` or `unknown`.
    pub fn is_present_text(&mut self, node: Node) -> Option<bool> {
        let kind = self.type_at(node.start(), node.end())?;
        let kind = self.non_nullable(&kind)?;
        (kind.flags & type_flags::ANY_OR_UNKNOWN == 0).then_some(kind.flags & type_flags::STRING_LIKE != 0)
    }

    /// Whether a member of the value's type, when it is there, goes by one of the names.
    pub fn is_named(&mut self, node: Node, names: &[&str]) -> bool {
        let members = self.non_nullable_members(node.start(), node.end()).unwrap_or_default();
        members.iter().any(|member| {
            self.symbol(member)
                .is_some_and(|symbol| names.contains(&symbol.name.as_str()))
        })
    }

    /// The name of the symbol of the value's type.
    pub fn symbol_name(&mut self, node: Node) -> Option<String> {
        let kind = self.type_at(node.start(), node.end())?;
        self.symbol(&kind).map(|symbol| symbol.name.clone())
    }

    /// The name of the symbol of the value's type, or else of the alias it was written as.
    pub fn root_name(&mut self, node: Node) -> Option<String> {
        let kind = self.type_at(node.start(), node.end())?;
        let named = self.symbol(&kind).map(|symbol| symbol.name.clone());
        named.or_else(|| self.alias_name(&kind))
    }

    /// Whether the alias the value's type was written as, or else its symbol, is declared in one of the packages.
    pub fn is_declared_in_package(&mut self, node: Node, packages: &[String]) -> bool {
        let Some(kind) = self.type_at(node.start(), node.end()) else {
            return false;
        };
        let declarations = if kind.alias_symbol.is_some() {
            self.alias_symbol(&kind).map(|symbol| symbol.declarations)
        } else {
            self.symbol(&kind).map(|symbol| symbol.declarations.clone())
        };
        declarations.unwrap_or_default().iter().any(|declaration| {
            packages
                .iter()
                .any(|name| declaration.contains(&format!("/node_modules/{name}/")))
        })
    }

    /// Whether the value is an array or a tuple, and which; `None` where that is not known.
    pub fn list_kind(&mut self, node: Node) -> Option<ListKind> {
        let kind = self.type_at(node.start(), node.end())?;
        if self.is_tuple_type(&kind) {
            return Some(ListKind::Tuple);
        }
        self.union_parts(&kind)
            .iter()
            .any(|member| self.is_array_type(member))
            .then_some(ListKind::Array)
    }

    /// Whether reading a property of a row runs code: a getter or a method instead of a column.
    pub fn is_computed_property(&mut self, owner: Node, name: &str) -> bool {
        let Some(kind) = self.type_at(owner.start(), owner.end()) else {
            return false;
        };
        self.property(&kind, name)
            .is_some_and(|property| property.flags & (symbol_flags::GET_ACCESSOR | symbol_flags::METHOD) != 0)
    }

    /// Whether the value is always an array or always a tuple.
    pub fn is_list(&mut self, node: Node) -> bool {
        let kind = self.type_at(node.start(), node.end());
        kind.is_some_and(|kind| self.is_array_type(&kind) || self.is_tuple_type(&kind))
    }

    /// Whether the value is an array or a tuple whose elements are all numeric.
    pub fn has_numeric_elements(&mut self, node: Node) -> bool {
        let Some(kind) = self.type_at(node.start(), node.end()) else {
            return false;
        };
        if !self.is_array_type(&kind) && !self.is_tuple_type(&kind) {
            return false;
        }
        let element = self.number_index_type(&kind);
        element.is_some_and(|element| self.union_parts(&element).iter().all(is_numeric))
    }
}
