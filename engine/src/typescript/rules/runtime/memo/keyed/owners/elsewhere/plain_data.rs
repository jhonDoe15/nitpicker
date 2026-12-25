//! Ported from `elsewhere/types/plain-data.mts`: what the type of a value says about what the value can hold.
use crate::typescript::rules::effects::views::At;
use crate::typescript::rules::typed::types::{Types, is_declaration_file};
use crate::typescript::types::nodes::parse_handle;
use crate::typescript::types::server::{Symbol, Type};
use crate::typescript::types::tables::type_flags as f;
use std::rc::Rc;

const MOST_TYPES: usize = 300;
const TEXTS: u32 = f::STRING | f::STRING_LITERAL | f::TEMPLATE_LITERAL | f::STRING_MAPPING;
const NUMBERS: u32 = f::NUMBER | f::NUMBER_LITERAL | f::ENUM | f::BIG_INT | f::BIG_INT_LITERAL;
const SYMBOLS: u32 = f::ES_SYMBOL | f::UNIQUE_ES_SYMBOL;
const NOTHING: u32 = f::VOID | f::UNDEFINED | f::NULL | f::NEVER;
const PLAIN: u32 = TEXTS | NUMBERS | SYMBOLS | NOTHING | f::BOOLEAN | f::BOOLEAN_LITERAL;
const CONTAINERS: [&str; 7] = [
    "Array",
    "Map",
    "Promise",
    "ReadonlyArray",
    "ReadonlyMap",
    "ReadonlySet",
    "Set",
];
const VALUES: [&str; 6] = ["ArrayBuffer", "Date", "Error", "RegExp", "URL", "Uint8Array"];

/// The types a value is made of, and whether each of them was read to the end.
struct Contents {
    types: Vec<Type>,
    is_plain: bool,
}

fn is_built_in(symbol: &Symbol) -> bool {
    symbol
        .declarations
        .iter()
        .any(|declaration| parse_handle(declaration).is_some_and(|(_, _, path)| is_declaration_file(path)))
}

fn member_types(types: &mut Types, kind: &Type) -> Option<Vec<Type>> {
    if types.signature_count(kind, false) + types.signature_count(kind, true) > 0 {
        return None;
    }
    let mut found = Vec::new();
    for property in types.properties(kind) {
        found.extend(types.type_of_symbol(&property));
    }
    found.extend(types.index_value_types(kind));
    (!found.is_empty()).then_some(found)
}

/// `innerTypes`: `None` when the type can hold what nobody can tell, such as a function.
fn inner_types(types: &mut Types, kind: &Type) -> Option<Vec<Type>> {
    if kind.flags & f::UNION_OR_INTERSECTION != 0 {
        return Some(types.parts(kind).to_vec());
    }
    if kind.flags & f::OBJECT == 0 {
        return None;
    }
    let symbol = types.symbol(kind).filter(|symbol| is_built_in(symbol));
    let name = symbol.as_ref().map_or("", |symbol| symbol.name.as_str());
    if CONTAINERS.contains(&name) || types.is_tuple_type(kind) {
        return Some(types.type_arguments(kind));
    }
    if VALUES.contains(&name) {
        Some(Vec::new())
    } else {
        member_types(types, kind)
    }
}

fn contents_of(types: &mut Types, node: &At) -> Contents {
    let mut found: Vec<Type> = types.type_at_handle(&node.handle()).into_iter().collect();
    let mut is_plain = !found.is_empty();
    let mut next = 0;
    while let Some(kind) = found.get(next).cloned().filter(|_| found.len() <= MOST_TYPES) {
        next += 1;
        if kind.flags & PLAIN != 0 {
            continue;
        }
        let inner = inner_types(types, &kind);
        is_plain &= inner.is_some();
        for each in inner.unwrap_or_default() {
            if !found.iter().any(|known| known.id == each.id) {
                found.push(each);
            }
        }
    }
    Contents {
        is_plain: is_plain && found.len() <= MOST_TYPES,
        types: found,
    }
}

/// `isPlainData`: whether the type of the value leaves no room for a function that keeps the owner.
pub fn is_plain_data(types: &mut Types, node: &At) -> bool {
    contents_of(types, node).is_plain
}

fn made_by(types: &mut Types, creation: &At) -> Option<Rc<Symbol>> {
    let kind = types.type_at_handle(&creation.handle())?;
    let made = types.awaited_parts(&kind);
    let symbol = made
        .first()
        .filter(|_| made.len() == 1)
        .and_then(|made| types.symbol(made))?;
    (!is_built_in(&symbol)).then_some(symbol)
}

/// `givesBack`: whether the created owner is somewhere in the result.
pub fn gives_back(types: &mut Types, result: &At, creation: &At) -> bool {
    let Some(owner) = made_by(types, creation) else {
        return false;
    };
    let contents = contents_of(types, result);
    contents
        .types
        .iter()
        .any(|kind| types.symbol(kind).is_some_and(|symbol| symbol.id == owner.id))
}
