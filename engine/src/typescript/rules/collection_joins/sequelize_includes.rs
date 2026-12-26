//! `sequelize-includes.mts`: the associations a Sequelize find includes, nested includes keyed by path, and a
//! `separate: true` include starting a query of its own.
use super::relation_types::{
    Joined, Relation, declared_in_package, instance_of, relation_named, relations_to, result_entity,
};
use super::{JoinSite, Joins, Orm};
use crate::typescript::rules::security_values::{is_true, member_name, property_named, resolved_value, string_value};
use crate::typescript::rules::support::view::Node;
use crate::typescript::types::server::Type;

const FINDS: [&str; 5] = ["findAll", "findOne", "findByPk", "findAndCountAll", "findOrCreate"];
const PACKAGES: [&str; 3] = ["sequelize", "sequelize-typescript", "@sequelize/core"];
const INCLUDE: &str = "include";

/// An include of the find itself, and the association it names.
pub struct TopInclude<'s> {
    pub entry: Node<'s>,
    pub name: String,
    pub many: bool,
}

struct WorkItem<'s> {
    owner: Option<Type>,
    include: Option<Node<'s>>,
    prefix: String,
    group: usize,
}

impl<'s> Joins<'_, '_, 's> {
    fn entries_of(&self, value: Option<Node<'s>>) -> Vec<Node<'s>> {
        let include = resolved_value(self.scopes, value);
        let entries = match include {
            Some(array) if array.is("ArrayExpression") => array.list("elements"),
            other => vec![other],
        };
        entries
            .into_iter()
            .filter_map(|entry| resolved_value(self.scopes, entry))
            .collect()
    }

    fn option(&self, entry: Node<'s>, name: &str) -> Option<Node<'s>> {
        if entry.is("ObjectExpression") {
            resolved_value(self.scopes, property_named(self.scopes, Some(entry), name))
        } else {
            None
        }
    }

    fn association_name(&self, entry: Node<'s>) -> Option<String> {
        if !entry.is("ObjectExpression") {
            return string_value(Some(entry));
        }
        let association = self.option(entry, "association");
        string_value(self.option(entry, "as"))
            .or_else(|| string_value(association))
            .or_else(|| {
                association
                    .filter(|association| association.is("MemberExpression"))
                    .and_then(member_name)
            })
    }

    fn by_model(&self, owner: Option<&Type>, model: Node<'s>) -> Option<(String, Relation)> {
        let mut types = self.types.borrow_mut();
        let target = instance_of(&mut types, model);
        let mut matches = relations_to(&mut types, owner, target.as_ref());
        if matches.len() == 1 { matches.pop() } else { None }
    }

    fn included_relation(&self, owner: Option<&Type>, entry: Node<'s>) -> Option<(String, Relation)> {
        if let Some(name) = self.association_name(entry) {
            let relation = relation_named(&mut self.types.borrow_mut(), owner, &name)?;
            return Some((name, relation));
        }
        let model = if entry.is("ObjectExpression") {
            self.option(entry, "model")
        } else {
            Some(entry)
        };
        let model = model.filter(|model| model.is("Identifier") || model.is("MemberExpression"))?;
        self.by_model(owner, model)
    }

    fn nested_work(
        &self,
        item: &WorkItem<'s>,
        entry: Node<'s>,
        groups: &mut Vec<Vec<(String, bool)>>,
    ) -> Option<WorkItem<'s>> {
        if self.option(entry, "all").is_some() {
            return None;
        }
        let (name, relation) = self.included_relation(item.owner.as_ref(), entry)?;
        let key = if item.prefix.is_empty() {
            name
        } else {
            format!("{}.{name}", item.prefix)
        };
        let separate = self.option(entry, "separate").is_some_and(is_true);
        if !separate && let Some(group) = groups.get_mut(item.group) {
            group.push((key.clone(), relation.many));
        }
        let group = if separate {
            groups.push(Vec::new());
            groups.len() - 1
        } else {
            item.group
        };
        Some(WorkItem {
            owner: relation.target,
            include: self.option(entry, INCLUDE),
            prefix: key,
            group,
        })
    }

    fn groups_of(&self, root: WorkItem<'s>) -> Vec<Vec<(String, bool)>> {
        let mut groups = vec![Vec::new()];
        let mut pending = vec![root];
        let mut index = 0;
        while index < pending.len() {
            let entries = if pending[index].include.is_some() {
                self.entries_of(pending[index].include)
            } else {
                Vec::new()
            };
            for entry in entries {
                if let Some(work) = self.nested_work(&pending[index], entry, &mut groups) {
                    pending.push(work);
                }
            }
            index += 1;
        }
        groups
    }

    /// `topLevelIncludes`.
    pub fn top_level_includes(&self, owner: &Type, options: Node<'s>) -> Vec<TopInclude<'s>> {
        self.entries_of(property_named(self.scopes, Some(options), INCLUDE))
            .into_iter()
            .filter_map(|entry| {
                let (name, relation) = self.included_relation(Some(owner), entry)?;
                Some(TopInclude {
                    entry,
                    name,
                    many: relation.many,
                })
            })
            .collect()
    }

    /// `includeJoins`: one join site per query a Sequelize find with `include` runs.
    pub fn include_joins(&self, call: Node<'s>) -> Vec<JoinSite<'s>> {
        let name = call
            .node("callee")
            .filter(|callee| callee.is("MemberExpression"))
            .and_then(member_name);
        if !name.is_some_and(|name| FINDS.contains(&name.as_str())) {
            return Vec::new();
        }
        let resolved = call
            .list("arguments")
            .into_iter()
            .filter_map(|argument| resolved_value(self.scopes, argument));
        let options = resolved
            .filter(|argument| {
                argument.is("ObjectExpression") && property_named(self.scopes, Some(*argument), INCLUDE).is_some()
            })
            .last();
        let Some(options) = options else { return Vec::new() };
        if !declared_in_package(&mut self.types.borrow_mut(), call, &PACKAGES) {
            return Vec::new();
        }
        let owner = result_entity(&mut self.types.borrow_mut(), call);
        let root = WorkItem {
            owner,
            include: property_named(self.scopes, Some(options), INCLUDE),
            prefix: String::new(),
            group: 0,
        };
        self.groups_of(root)
            .into_iter()
            .map(|group| {
                let mut joined = Joined::default();
                for (key, many) in group {
                    joined.set(key, many);
                }
                JoinSite {
                    orm: Orm::Sequelize,
                    node: options,
                    joined,
                }
            })
            .collect()
    }
}
