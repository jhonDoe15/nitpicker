//! What the `Set`, `Map` and `reduce` suggestions ask: whether an item can be `NaN` or `undefined`, how its type is
//! written, whether a list holds objects with a plain string key, and whether an item can be a promise.
use super::NULLISH;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::nodes::parse_handle;
use crate::typescript::types::server::Type;
use crate::typescript::types::tables::{kind, type_flags};
use regex::Regex;
use std::sync::LazyLock;

const NEVER_NAN: u32 = type_flags::STRING_LIKE
    | type_flags::BOOLEAN_LIKE
    | type_flags::BIG_INT_LIKE
    | type_flags::ES_SYMBOL_LIKE
    | NULLISH
    | type_flags::OBJECT
    | type_flags::NON_PRIMITIVE;
const NEVER_UNDEFINED: u32 = type_flags::STRING_LIKE
    | type_flags::NUMBER_LIKE
    | type_flags::BOOLEAN_LIKE
    | type_flags::BIG_INT_LIKE
    | type_flags::ES_SYMBOL_LIKE
    | type_flags::NULL
    | type_flags::OBJECT
    | type_flags::NON_PRIMITIVE;
const PLAIN_PROPERTY: &[u32] = &[
    kind::PROPERTY_SIGNATURE,
    kind::PROPERTY_DECLARATION,
    kind::PROPERTY_ASSIGNMENT,
    kind::SHORTHAND_PROPERTY_ASSIGNMENT,
];
const UNRESOLVED: u32 = type_flags::ANY | type_flags::UNKNOWN | type_flags::TYPE_PARAMETER | type_flags::NEVER;
const MAX_TEXT: usize = 120;
static UNPRINTABLE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"import\(|typeof |\b(?:any|unknown|never)\b").expect("pattern"));

type Extent = (u32, u32);

impl Types {
    fn every_part_is(&mut self, kind: &Type, flags: u32) -> bool {
        self.union_parts(kind).iter().all(|member| member.flags & flags != 0)
    }

    /// `isStringLike` of the type at a node.
    pub fn is_string_like_at(&mut self, (start, end): Extent) -> bool {
        self.type_at(start, end)
            .is_some_and(|kind| self.every_part_is(&kind, type_flags::STRING_LIKE))
    }

    /// `canBeUndefined` of the type at a node.
    pub fn can_be_undefined_at(&mut self, (start, end): Extent) -> bool {
        self.type_at(start, end)
            .is_some_and(|kind| !self.every_part_is(&kind, NEVER_UNDEFINED))
    }

    /// `excludesNaN`: the array's item types are known, and none of them holds `NaN`.
    pub fn items_exclude_nan(&mut self, (start, end): Extent) -> bool {
        self.array_item_types(start, end)
            .is_some_and(|items| !items.is_empty() && items.iter().all(|item| self.every_part_is(item, NEVER_NAN)))
    }

    /// Every member of the type is an array, and none a tuple.
    pub fn holds_no_tuples(&mut self, (start, end): Extent) -> bool {
        self.non_nullable_members(start, end)
            .is_some_and(|members| members.iter().all(|member| self.is_array_type(member)))
    }

    fn sole_item_type(&mut self, (start, end): Extent) -> Option<Type> {
        let items = self.array_item_types(start, end)?;
        let [item] = items.as_slice() else { return None };
        Some(item.clone())
    }

    /// `printedType`: the type as source text at the site, when it can be written there.
    pub fn written_type(&mut self, kind: &Type, (start, end): Extent) -> Option<String> {
        let location = self.handle_at(None, start, end)?;
        let text = self.type_text_at(kind, &location);
        let printable = !text.is_empty() && text.encode_utf16().count() <= MAX_TEXT && !UNPRINTABLE.is_match(&text);
        printable.then_some(text)
    }

    /// The written type of the one kind of item an array holds, which is never `undefined`, and whether it is a string.
    pub fn present_item(&mut self, list: Extent, site: Extent) -> Option<(String, bool)> {
        let item = self.sole_item_type(list)?;
        if !self.every_part_is(&item, NEVER_UNDEFINED) {
            return None;
        }
        let text = self.written_type(&item, site)?;
        Some((text, self.every_part_is(&item, type_flags::STRING_LIKE)))
    }

    fn has_plain_string_key(&mut self, item: &Type, key: &str, (start, end): Extent) -> bool {
        let Some(symbol) = self.property(item, key) else {
            return false;
        };
        let plain = symbol
            .value_declaration
            .as_deref()
            .and_then(parse_handle)
            .is_some_and(|(_, kind, _)| PLAIN_PROPERTY.contains(&kind));
        plain
            && self
                .symbol_type_at(&symbol, start, end)
                .is_some_and(|kind| self.every_part_is(&kind, type_flags::STRING_LIKE))
    }

    /// `checkedItem`: the item type of a list of objects whose `key` is a plain string property, looked up by a string.
    pub fn keyed_item(&mut self, list: Extent, (key, key_node): (&str, Extent), value: Extent) -> Option<Type> {
        if !self.holds_no_tuples(list) {
            return None;
        }
        let item = self.sole_item_type(list)?;
        let whole = self.type_at(list.0, list.1)?;
        let nullable = self
            .union_parts(&whole)
            .iter()
            .any(|member| member.flags & NULLISH != 0);
        let keyed = !nullable
            && item.flags & type_flags::UNION == 0
            && self.is_never_falsy_object(&item)
            && self.has_plain_string_key(&item, key, key_node)
            && self.is_string_like_at(value);
        keyed.then_some(item)
    }

    fn is_plain_value(&mut self, item: &Type) -> bool {
        let mut pending = vec![item.clone()];
        while let Some(kind) = pending.pop() {
            let constraint = (kind.flags & UNRESOLVED != 0)
                .then(|| self.base_constraint(&kind))
                .flatten();
            let base = constraint.unwrap_or(kind);
            if base.flags & type_flags::UNION != 0 {
                pending.extend(self.parts(&base).iter().cloned());
                continue;
            }
            let apparent = self.apparent(&base);
            if base.flags & UNRESOLVED != 0 || apparent.is_none_or(|kind| self.property(&kind, "then").is_some()) {
                return false;
            }
        }
        true
    }

    /// `hasPlainItems`: an array whose items are known and none has a `then`.
    pub fn has_plain_items(&mut self, start: u32, end: u32) -> bool {
        self.array_item_types(start, end)
            .is_some_and(|items| items.iter().all(|item| self.is_plain_value(item)))
    }
}
