//! The class declaration a type stands for, and the base class a class extends.
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::nodes::{NodeTable, parse_handle};
use crate::typescript::types::server::Type;
use crate::typescript::types::tables::kind;
use std::sync::Arc;

impl Types {
    pub(crate) fn entity_tree(&mut self, handle: &str) -> Option<(Arc<NodeTable>, u32, String)> {
        let (index, _, path) = parse_handle(handle)?;
        let table = self.session.table(path);
        let table = self.answered(table.map(Some))?;
        Some((table, index, path.to_string()))
    }

    pub(crate) fn entity_class_of(&mut self, kind: &Type) -> Option<String> {
        let symbol = self.symbol(kind)?;
        symbol
            .declarations
            .iter()
            .find(|declaration| parse_handle(declaration).is_some_and(|(_, found, _)| found == kind::CLASS_DECLARATION))
            .cloned()
    }

    /// The class declaration of the type at an extent, looking through `null`, `undefined` and an array's items.
    pub(super) fn entity_class_at(&mut self, start: u32, end: u32) -> Option<String> {
        let Some(found) = self.type_at(start, end) else {
            self.refuse("no type for a loaded entity");
            return None;
        };
        let plain = self.non_nullable(&found).unwrap_or(found);
        let element = self.number_index_type(&plain).unwrap_or(plain);
        self.entity_class_of(&element)
    }

    /// The class the first `extends` clause names, by the type the compiler gives that clause.
    pub(crate) fn entity_base(&mut self, class: &str) -> Option<String> {
        let (table, index, path) = self.entity_tree(class)?;
        let clause = table
            .listed(index, "heritageClauses")
            .into_iter()
            .find(|clause| !table.node_text(*clause).starts_with("implements"))?;
        let base = *table.listed(clause, "types").first()?;
        let found = self.session.type_at(&table.handle(base, &path));
        let found = self.answered(found)?;
        self.entity_class_of(&found)
    }
}
