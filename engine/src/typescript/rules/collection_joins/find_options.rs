//! `find-options.mts`: the relations a TypeORM find loads (`relations`, unless `relationLoadStrategy: 'query'`)
//! and the populate paths of a MikroORM find with the joined strategy.
use super::relation_types::{Joined, declared_in_package, join_paths, result_entity};
use super::{JoinSite, Joins, Orm};
use crate::typescript::rules::security_values::{member_name, property_named, resolved_value, static_key, string_value};
use crate::typescript::rules::support::view::{Node, Value};

const TYPEORM_FINDS: [&str; 4] = ["find", "findOne", "findOneOrFail", "findAndCount"];
const MIKRO_ORM_FINDS: [&str; 5] = ["find", "findOne", "findOneOrFail", "findAll", "findAndCount"];
const MIKRO_ORM_WILDCARDS: [&str; 2] = ["*", "$infer"];
const JOINED: &str = "joined";
const SELECT_IN: &str = "select-in";

fn called_name(call: Node) -> Option<String> {
    call.node("callee").filter(|callee| callee.is("MemberExpression")).and_then(member_name)
}

impl<'s> Joins<'_, '_, 's> {
    /// `optionsWith`: the last argument that resolves to an object with this property.
    fn options_with(&self, call: Node<'s>, name: &str) -> Option<Node<'s>> {
        let arguments = call.list("arguments");
        let resolved = arguments.into_iter().map(|argument| resolved_value(self.scopes, argument));
        resolved.flatten().filter(|argument| argument.is("ObjectExpression") && property_named(self.scopes, Some(*argument), name).is_some()).last()
    }

    fn object_entries(&self, object: Node<'s>, prefix: &[String]) -> Vec<(Vec<String>, Option<Node<'s>>)> {
        let mut entries = Vec::new();
        for property in object.nodes("properties").into_iter().filter(|property| property.is("Property")) {
            let Some(key) = static_key(property) else { continue };
            let value = resolved_value(self.scopes, property.node("value"));
            if value.is_some_and(|value| value.is("Literal") && value.get("value") != Value::Bool(true)) {
                continue;
            }
            let mut path = prefix.to_vec();
            path.push(key);
            entries.push((path, value));
        }
        entries
    }

    fn object_paths(&self, object: Node<'s>) -> Vec<Vec<String>> {
        let mut pending = self.object_entries(object, &[]);
        let mut index = 0;
        while index < pending.len() {
            let (path, value) = pending[index].clone();
            if let Some(value) = value.filter(|value| value.is("ObjectExpression")) {
                let nested = self.object_entries(value, &path);
                pending.extend(nested);
            }
            index += 1;
        }
        pending.into_iter().map(|(path, _)| path).collect()
    }

    /// `listedPaths`: the dotted paths of a `relations` or `populate` value.
    fn listed_paths(&self, value: Option<Node<'s>>) -> Vec<Vec<String>> {
        let list = resolved_value(self.scopes, value);
        if let Some(object) = list.filter(|list| list.is("ObjectExpression")) {
            return self.object_paths(object);
        }
        let entries: Vec<Option<Node>> = match list {
            Some(array) if array.is("ArrayExpression") => array.list("elements"),
            other => vec![other],
        };
        entries
            .into_iter()
            .filter_map(|entry| string_value(resolved_value(self.scopes, entry)))
            .filter(|text| !MIKRO_ORM_WILDCARDS.contains(&text.as_str()))
            .map(|text| text.split(':').next().unwrap_or_default().split('.').map(str::to_string).collect())
            .collect()
    }

    fn named_value(&self, options: Node<'s>, name: &str) -> Option<Node<'s>> {
        resolved_value(self.scopes, property_named(self.scopes, Some(options), name))
    }

    fn is_query_strategy(&self, options: Node<'s>) -> bool {
        string_value(self.named_value(options, "relationLoadStrategy")).as_deref() == Some("query")
    }

    fn strategy_of(&self, options: Node<'s>) -> Option<String> {
        let strategy = self.named_value(options, "strategy");
        if let Some(member) = strategy.filter(|strategy| strategy.is("MemberExpression")) {
            return Some(if member_name(member).as_deref() == Some("JOINED") { JOINED } else { SELECT_IN }.to_string());
        }
        string_value(strategy)
    }

    fn is_joined_strategy(&self, options: Node<'s>) -> bool {
        match self.strategy_of(options) {
            Some(strategy) => strategy == JOINED,
            None => self.joins_by_default,
        }
    }

    fn site(&self, orm: Orm, call: Node<'s>, options: Node<'s>, value: Option<Node<'s>>) -> JoinSite<'s> {
        let paths = self.listed_paths(value);
        let mut types = self.types.borrow_mut();
        let root = result_entity(&mut types, call);
        let joined: Joined = join_paths(&mut types, root, &paths);
        JoinSite { orm, node: options, joined }
    }

    fn typeorm_joins(&self, call: Node<'s>) -> Option<JoinSite<'s>> {
        let options = self.options_with(call, "relations")?;
        if self.is_query_strategy(options) || !declared_in_package(&mut self.types.borrow_mut(), call, &["typeorm"]) {
            return None;
        }
        Some(self.site(Orm::TypeOrm, call, options, property_named(self.scopes, Some(options), "relations")))
    }

    fn mikro_orm_joins(&self, call: Node<'s>) -> Option<JoinSite<'s>> {
        let options = self.options_with(call, "populate")?;
        if !self.is_joined_strategy(options) || !declared_in_package(&mut self.types.borrow_mut(), call, &["@mikro-orm"]) {
            return None;
        }
        Some(self.site(Orm::MikroOrm, call, options, property_named(self.scopes, Some(options), "populate")))
    }

    /// `findJoins`: the relations a TypeORM or MikroORM find call joins.
    pub fn find_joins(&self, call: Node<'s>) -> Option<JoinSite<'s>> {
        let name = called_name(call)?;
        let typeorm = if TYPEORM_FINDS.contains(&name.as_str()) { self.typeorm_joins(call) } else { None };
        typeorm.or_else(|| if MIKRO_ORM_FINDS.contains(&name.as_str()) { self.mikro_orm_joins(call) } else { None })
    }
}
