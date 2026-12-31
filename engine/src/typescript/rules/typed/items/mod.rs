//! What the fixes of the collection rules ask before they drop a copy or a test: the item types of an array, whether
//! an item can be falsy, whether a value is always there, and whether it can be spread into an object.
mod keys;

use crate::typescript::rules::truthiness::options::is_strict_null_checks;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::server::{Symbol, Type};
use crate::typescript::types::tables::{symbol_flags, type_flags};
use serde_json::{Value, json};

const FALSY: u32 = type_flags::ANY
    | type_flags::UNKNOWN
    | type_flags::NEVER
    | type_flags::VOID
    | type_flags::UNDEFINED
    | type_flags::NULL
    | type_flags::STRING_LIKE
    | type_flags::NUMBER_LIKE
    | type_flags::BIG_INT_LIKE
    | type_flags::BOOLEAN_LIKE
    | type_flags::ENUM_LIKE
    | type_flags::TYPE_PARAMETER
    | type_flags::INDEX
    | type_flags::INDEXED_ACCESS
    | type_flags::CONDITIONAL
    | type_flags::SUBSTITUTION;
const OBJECT: u32 = type_flags::OBJECT | type_flags::NON_PRIMITIVE;
const HOLE: u32 =
    type_flags::UNDEFINED | type_flags::VOID | type_flags::ANY | type_flags::UNKNOWN | type_flags::TYPE_PARAMETER;
const PRIMITIVE: u32 = type_flags::STRING_LIKE | type_flags::NUMBER_LIKE | type_flags::BOOLEAN_LIKE;
const ABSENT: u32 = type_flags::ANY
    | type_flags::UNKNOWN
    | type_flags::NEVER
    | type_flags::NULL
    | type_flags::UNDEFINED
    | type_flags::VOID;
const SPREADABLE: u32 =
    type_flags::ANY | type_flags::NON_PRIMITIVE | type_flags::OBJECT | type_flags::INSTANTIABLE_NON_PRIMITIVE;
pub(super) const NULLISH: u32 = type_flags::NULL | type_flags::UNDEFINED | type_flags::VOID;
const INTRINSIC_FALSY: &[&str] = &["getFalseType", "getBigIntType", "getNullType", "getUndefinedType"];

fn is_union(kind: &Type) -> bool {
    kind.flags & type_flags::UNION != 0
}

fn is_zero_bigint(value: &Value) -> bool {
    match value {
        Value::String(text) => text.trim_end_matches('n') == "0",
        other => other["base10Value"].as_str() == Some("0"),
    }
}

fn is_falsy_literal(kind: &Type) -> bool {
    let value = kind.value.as_ref();
    kind.flags & NULLISH != 0
        || (kind.flags & type_flags::STRING_LITERAL != 0 && value.and_then(Value::as_str) == Some(""))
        || (kind.flags & type_flags::NUMBER_LITERAL != 0 && value.and_then(Value::as_f64) == Some(0.0))
        || (kind.flags & type_flags::BIG_INT_LITERAL != 0 && value.is_some_and(is_zero_bigint))
        || (kind.flags & type_flags::BOOLEAN_LITERAL != 0 && is_false(kind))
}

/// `intrinsicName` of the `false` literal type; the compiler's API server sends it as the type's value.
pub fn is_false(kind: &Type) -> bool {
    kind.intrinsic_name.as_deref() == Some("false") || kind.value.as_ref().and_then(Value::as_bool) == Some(false)
}

impl Types {
    /// The members of a union, or the type alone.
    pub fn union_parts(&mut self, kind: &Type) -> Vec<Type> {
        if is_union(kind) {
            self.parts(kind).to_vec()
        } else {
            vec![kind.clone()]
        }
    }

    fn constraint_or_self(&mut self, kind: &Type) -> Type {
        self.base_constraint(kind).unwrap_or_else(|| kind.clone())
    }

    /// `arrayItemTypes`: the item types of a value that is only ever an array or a tuple.
    pub fn array_item_types(&mut self, start: u32, end: u32) -> Option<Vec<Type>> {
        let mut items = Vec::new();
        for member in self.non_nullable_members(start, end)? {
            let list = self.is_tuple_type(&member) || self.is_array_type(&member);
            if !list || !Types::is_reference(&member) {
                return None;
            }
            items.extend(self.type_arguments(&member));
        }
        Some(items)
    }

    /// `hasSingleItemType`: an array of one item type that is not a union.
    pub fn has_single_item_type(&mut self, start: u32, end: u32) -> bool {
        self.array_item_types(start, end)
            .is_some_and(|items| items.len() == 1 && !is_union(&items[0]))
    }

    /// `itemsMayBeHoles`: an item can be `undefined`, or the items are unknown.
    pub fn items_may_be_holes(&mut self, start: u32, end: u32) -> bool {
        let Some(items) = self.array_item_types(start, end) else {
            return true;
        };
        items.iter().any(|item| {
            let constraint = self.constraint_or_self(item);
            [item, &constraint]
                .into_iter()
                .any(|kind| self.union_parts(kind).iter().any(|member| member.flags & HOLE != 0))
        })
    }

    pub fn is_primitive_at(&mut self, start: u32, end: u32) -> bool {
        self.type_at(start, end).is_some_and(|kind| kind.flags & PRIMITIVE != 0)
    }

    pub fn may_be_tuple(&mut self, start: u32, end: u32) -> bool {
        self.type_at(start, end)
            .is_some_and(|kind| self.union_parts(&kind).iter().any(|member| member.is_tuple))
    }

    fn literal_type(&mut self, method: &'static str, value: Option<Value>) -> Option<Type> {
        let parameters = value.map_or_else(|| json!({}), |value| json!({ "value": value }));
        self.about(method, 0, || parameters)
    }

    fn accepts_falsy_value(&mut self, kind: &Type) -> bool {
        let mut values = vec![
            self.literal_type("getStringLiteralType", Some(json!(""))),
            self.literal_type("getNumberLiteralType", Some(json!(0))),
        ];
        values.extend(INTRINSIC_FALSY.iter().map(|method| self.literal_type(method, None)));
        values
            .iter()
            .any(|value| value.as_ref().is_none_or(|falsy| self.is_assignable(falsy, kind)))
    }

    pub(super) fn is_never_falsy_object(&mut self, kind: &Type) -> bool {
        self.union_parts(kind).iter().all(|part| {
            let member = self.constraint_or_self(part);
            member.flags & FALSY == 0 && member.flags & OBJECT != 0 && !self.accepts_falsy_value(&member)
        })
    }

    /// `hasNeverFalsyItems`: an array whose every item is an object, so an item found in it is never falsy.
    pub fn has_never_falsy_items(&mut self, start: u32, end: u32) -> bool {
        self.array_item_types(start, end)
            .is_some_and(|items| !items.is_empty() && items.iter().all(|item| self.is_never_falsy_object(item)))
    }

    fn leaves_of(&mut self, kind: Type) -> Vec<Type> {
        let mut pending = vec![kind];
        let mut leaves = Vec::new();
        while let Some(current) = pending.pop() {
            if is_union(&current) {
                pending.extend(self.parts(&current).iter().cloned());
                continue;
            }
            match self.base_constraint(&current) {
                Some(constraint) if constraint.id != current.id => pending.push(constraint),
                _ => leaves.push(current),
            }
        }
        leaves
    }

    /// `isPresentValue`: with strict null checks, the type leaves out `null`, `undefined` and everything unknown.
    pub fn is_present_value(&mut self, start: u32, end: u32) -> bool {
        if !self.asks_types() || !is_strict_null_checks(&self.session.project.options) {
            return false;
        }
        let Some(kind) = self.type_at(start, end) else {
            return false;
        };
        self.leaves_of(kind).iter().all(|leaf| leaf.flags & ABSENT == 0)
    }

    fn is_spreadable_leaf(&mut self, kind: &Type) -> bool {
        let mut pending = vec![kind.clone()];
        while let Some(current) = pending.pop() {
            if current.flags & type_flags::UNION_OR_INTERSECTION != 0 {
                pending.extend(self.parts(&current).iter().cloned());
            } else if current.flags & SPREADABLE == 0 {
                return false;
            }
        }
        true
    }

    /// `canSpreadValue`: every value the type allows, other than the falsy ones, is an object.
    pub fn can_spread_value(&mut self, start: u32, end: u32) -> bool {
        let Some(kind) = self.type_at(start, end) else {
            return false;
        };
        let mut remaining = Vec::new();
        for member in self.union_parts(&kind) {
            let constraint = self.constraint_or_self(&member);
            remaining.extend(self.union_parts(&constraint));
        }
        remaining.retain(|member| !is_falsy_literal(member));
        !remaining.is_empty() && remaining.iter().all(|member| self.is_spreadable_leaf(member))
    }

    /// Whether the name with this extent reads an accessor, or nothing the compiler knows.
    pub fn may_be_accessor(&mut self, start: u32, end: u32) -> bool {
        let symbol = self
            .handle_at(None, start, end)
            .and_then(|handle| self.symbol_at_handle(&handle));
        symbol.is_none_or(|symbol| symbol.flags & symbol_flags::ACCESSOR != 0)
    }

    /// Whether the global value `name` has the property, as the project's `lib` declares it.
    pub fn global_has_property(&mut self, name: &str, property: &str) -> bool {
        let parameters = json!({ "name": name, "meaning": symbol_flags::VARIABLE, "excludeGlobals": false });
        let found: Result<Option<Symbol>, String> = self.session.ask("resolveName", parameters);
        let kind = self.answered(found).and_then(|symbol| self.type_of_symbol(&symbol));
        kind.is_some_and(|kind| self.property(&kind, property).is_some())
    }
}
