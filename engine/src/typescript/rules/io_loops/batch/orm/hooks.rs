//! `hasPerRowEffects`: the entity has listeners, a version column, or an update date column a bulk statement
//! would skip or stamp once for rows a key list may name twice.
use crate::typescript::rules::effects::views::At;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::rules::typed::versions::trees::decorators;
use crate::typescript::types::server::Type;

const LISTENERS: [&str; 11] = [
    "BeforeInsert",
    "AfterInsert",
    "BeforeUpdate",
    "AfterUpdate",
    "BeforeRemove",
    "AfterRemove",
    "BeforeSoftRemove",
    "AfterSoftRemove",
    "BeforeRecover",
    "AfterRecover",
    "AfterLoad",
];
const VERSION: &str = "VersionColumn";
const UPDATE_DATE: &str = "UpdateDateColumn";

impl Types {
    fn member_decorators(&mut self, entity: &Type) -> Vec<String> {
        let mut names = Vec::new();
        for symbol in self.properties(entity) {
            let declarations: Vec<At> = symbol
                .declarations
                .iter()
                .filter_map(|handle| At::of(self, handle))
                .collect();
            for declaration in declarations {
                for decorator in decorators(&declaration.table, declaration.index) {
                    names.push(self.typeorm_name(&declaration.to(decorator)).unwrap_or_default());
                }
            }
        }
        names
    }

    /// `hasPerRowEffects`.
    pub(crate) fn has_per_row_effects(&mut self, entity: &Type, unique_keys: bool) -> bool {
        self.member_decorators(entity)
            .iter()
            .any(|name| LISTENERS.contains(&name.as_str()) || name == VERSION || (name == UPDATE_DATE && !unique_keys))
    }
}
