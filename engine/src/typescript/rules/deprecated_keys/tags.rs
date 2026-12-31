//! Whether a symbol is deprecated: by a tag of its own, or by one of the declaration it overrides or implements,
//! whose documentation it takes over.
use super::RULE;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::nodes::{NodeTable, parse_handle};
use crate::typescript::types::server::{Symbol, Type};
use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize, Clone)]
struct Tag {
    name: String,
}

fn has_tag(types: &mut Types, symbol: &Symbol) -> bool {
    let tags: Option<Vec<Tag>> = types.about("getJsDocTags", symbol.id, || json!({ "symbol": symbol.id }));
    tags.unwrap_or_default().iter().any(|tag| tag.name == "deprecated")
}

/// The types the class or interface around a declaration extends or implements.
fn heritage_of(table: &NodeTable, declaration: u32, path: &str) -> Vec<String> {
    let clauses = table.listed(table.owner(declaration), "heritageClauses").into_iter();
    clauses
        .flat_map(|clause| table.listed(clause, "types"))
        .map(|above| table.handle(above, path))
        .collect()
}

/// Whether a type above the one that declares the property deprecates it. The answer is kept before it is worked
/// out, which also ends a circle of types.
fn is_inherited(types: &mut Types, declaration: &str, name: &str) -> bool {
    let question = format!("{RULE} above {declaration}");
    if let Some(known) = types.kept.get(&question) {
        return *known;
    }
    types.kept.insert(question.clone(), false);
    let Some((index, _, path)) = parse_handle(declaration) else {
        return false;
    };
    let table = types.session.table(path);
    let Some(table) = types.answered(table.map(Some)) else {
        return false;
    };
    let found = heritage_of(&table, index, path).iter().any(|above| {
        let above = types.session.type_at(above);
        let above: Option<Type> = types.answered(above);
        let property = above.and_then(|above| types.property(&above, name));
        property.is_some_and(|property| is_deprecated(types, &property))
    });
    types.kept.insert(question, found);
    found
}

/// Whether each declaration has the tag. A property that a type such as `Omit` makes from a union has the
/// declarations of all the members, and the tags of all of them.
fn is_tagged_everywhere(types: &mut Types, symbol: &Symbol) -> bool {
    symbol.declarations.len() < 2
        || symbol.declarations.iter().all(|declaration| {
            let found: Result<Option<Symbol>, String> =
                types.session.ask("getSymbolOfNode", json!({ "location": declaration }));
            types.answered(found).is_none_or(|own| has_tag(types, &own))
                || is_inherited(types, declaration, &symbol.name)
        })
}

/// Whether the symbol or something it stands for is deprecated.
pub fn is_marked(types: &mut Types, symbol: &Symbol) -> bool {
    has_tag(types, symbol)
        || symbol
            .declarations
            .iter()
            .any(|declaration| is_inherited(types, declaration, &symbol.name))
}

pub fn is_deprecated(types: &mut Types, symbol: &Symbol) -> bool {
    is_marked(types, symbol) && is_tagged_everywhere(types, symbol)
}
