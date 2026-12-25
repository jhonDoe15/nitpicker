//! `deleted/`: soft-deleted rows. This file is `SoftDelete.java`: the entities with a soft-delete flag and no
//! restriction that hides deleted rows, and their table names. `SoftDeleteFilterMissing` and
//! `DeletedItemInMemory` are built on it.
pub mod in_memory;
pub mod query_filter;
mod query_reads;

use crate::java::effects::classes::annotations::{self, Annotated};
use crate::java::effects::classes::index::ClassIndex;
use crate::java::effects::jdk;
use regex::Regex;
use std::collections::HashMap;
use std::sync::LazyLock;

/// `SoftDelete.Flag`: the field that marks a row deleted and its column.
#[derive(Debug, Clone)]
pub struct Flag {
    pub property: String,
    pub column: String,
}

impl Flag {
    pub fn mentioned_in(&self, text: &str) -> bool {
        let lower = text.to_lowercase();
        let bare = match self.property.strip_prefix("is") {
            Some(rest) if rest.starts_with(|first: char| first.is_ascii_uppercase()) => rest,
            _ => &self.property,
        };
        lower.contains(&bare.to_lowercase()) || lower.contains(&self.column.to_lowercase())
    }
}

const NAMES: &[&str] = &[
    "deleted",
    "deletedat",
    "isdeleted",
    "archived",
    "archivedat",
    "isarchived",
    "hidden",
    "ishidden",
    "visibility",
    "isvisible",
    "trashedat",
    "removedat",
];
const PERSISTENT: &[&str] = &[
    "Ljakarta/persistence/Entity;",
    "Ljavax/persistence/Entity;",
    "Ljakarta/persistence/MappedSuperclass;",
    "Ljavax/persistence/MappedSuperclass;",
];
const RESTRICTIONS: &[&str] = &[
    "Lorg/hibernate/annotations/SQLRestriction;",
    "Lorg/hibernate/annotations/Where;",
    "Lorg/hibernate/annotations/FilterDef;",
    "Lorg/hibernate/annotations/SoftDelete;",
];
const COLUMNS: &[&str] = &["Ljakarta/persistence/Column;", "Ljavax/persistence/Column;"];
const TABLES: &[&str] = &["Ljakarta/persistence/Table;", "Ljavax/persistence/Table;"];
static CAMEL: LazyLock<Regex> = LazyLock::new(|| Regex::new("([a-z0-9])([A-Z])").expect("pattern"));

/// `SoftDelete.snake`.
pub fn snake(name: &str) -> String {
    CAMEL.replace_all(name, "${1}_${2}").to_lowercase()
}

/// `SoftDelete.simple`.
pub fn simple(kind: &str) -> String {
    kind[kind.rfind('/').map_or(0, |slash| slash + 1)..].replace('$', ".")
}

fn normal(name: &str) -> String {
    name.replace('_', "").to_lowercase()
}

pub struct SoftDelete<'a> {
    index: &'a ClassIndex,
    /// The flagged entities, in the order the Java pass's `HashMap` iterates them.
    flags: Vec<(String, Vec<Flag>)>,
    tables: HashMap<String, String>,
}

impl<'a> SoftDelete<'a> {
    pub fn new(index: &'a ClassIndex) -> SoftDelete<'a> {
        let mut soft = SoftDelete {
            index,
            flags: Vec::new(),
            tables: HashMap::new(),
        };
        let mut flags = Vec::new();
        for node in index.project_classes() {
            let class = &node.class;
            if index.is_external(&class.name) || class.any_annotation(&PERSISTENT[..2]).is_none() {
                continue;
            }
            let found = soft.flags_of(&class.name);
            if !found.is_empty() && !soft.restricted(&class.name) {
                flags.retain(|(known, _): &(String, Vec<Flag>)| *known != *class.name);
                flags.push((class.name.to_string(), found));
            }
            let names = annotations::strings(class.any_annotation(TABLES), "name");
            let table = names.first().cloned().unwrap_or_else(|| snake(&simple(&class.name)));
            soft.tables.insert(class.name.to_string(), table);
        }
        soft.flags = jdk::by_text(flags);
        soft
    }

    pub fn flags(&self) -> &[(String, Vec<Flag>)] {
        &self.flags
    }

    pub fn is_flagged(&self, entity: &str) -> bool {
        self.flags.iter().any(|(known, _)| known == entity)
    }

    pub fn of(&self, entity: &str) -> &[Flag] {
        self.flags
            .iter()
            .find(|(known, _)| known == entity)
            .map_or(&[], |(_, flags)| flags)
    }

    pub fn table(&self, entity: &str) -> String {
        self.tables
            .get(entity)
            .cloned()
            .unwrap_or_else(|| snake(&simple(entity)))
    }

    fn lineage(&self, name: &str) -> Vec<String> {
        let ancestors = self.index.ancestors(name);
        std::iter::once(name.to_string())
            .chain(ancestors.order.iter().map(|it| it.to_string()))
            .collect()
    }

    fn restricted(&self, name: &str) -> bool {
        let restricts = |kind: &String| {
            self.index
                .node(kind)
                .is_some_and(|parent| parent.class.any_annotation(RESTRICTIONS).is_some())
        };
        self.lineage(name).iter().any(restricts)
    }

    fn flags_of(&self, name: &str) -> Vec<Flag> {
        let mut found = Vec::new();
        for kind in self.lineage(name) {
            let Some(parent) = self.index.node(&kind) else { continue };
            for field in &parent.class.fields {
                let names = annotations::strings(field.any_annotation(COLUMNS), "name");
                let declared = names.first().cloned().unwrap_or_else(|| snake(&field.name));
                let flagged =
                    NAMES.contains(&normal(&field.name).as_str()) || NAMES.contains(&normal(&declared).as_str());
                if flagged && !field.desc.contains("Collection") {
                    found.push(Flag {
                        property: field.name.to_string(),
                        column: declared,
                    });
                }
            }
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::{Flag, snake};

    #[test]
    fn names_and_mentions() {
        assert_eq!(snake("OrderLineItem"), "order_line_item");
        assert_eq!(snake("a1B2C"), "a1_b2_c");
        let flag = Flag {
            property: "isDeleted".into(),
            column: "del_flag".into(),
        };
        assert!(flag.mentioned_in("where o.DELETED = false") && flag.mentioned_in("del_flag = 0"));
        assert!(!flag.mentioned_in("where o.active = true"));
    }
}
