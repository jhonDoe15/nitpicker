//! `no-multiple-collection-joins`: two or more to-many relations joined into one query (TypeORM find `relations`
//! and query builder joins, Sequelize `include`, MikroORM joined `populate`), so the rows multiply.
mod find_options;
mod query_builders;
mod relation_types;
mod sequelize_includes;

use crate::typescript::rules::Context;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use relation_types::{Joined, crossed_collections};
use std::cell::RefCell;

const RULE: &str = "no-multiple-collection-joins";
const PRODUCT: &str = "{{first}} and {{second}} are both to-many relations joined into one query, so the database returns every {{first}} row once for each {{second}} row.";
const EXCEPTION: &str = "An exception fits only when both relations are known to stay small.";

#[derive(Clone, Copy)]
pub enum Orm {
    TypeOrm,
    Sequelize,
    MikroOrm,
}

pub struct JoinSite<'s> {
    pub orm: Orm,
    pub node: Node<'s>,
    pub joined: Joined,
}

pub struct Joins<'c, 'a, 's> {
    pub scopes: &'c Scopes<'a, 's>,
    pub types: &'c RefCell<Types>,
    /// Whether a MikroORM find without a `strategy` joins: the project's MikroORM major and config decide.
    pub joins_by_default: bool,
}

fn message(orm: Orm, first: &str, second: &str) -> String {
    let advice = match orm {
        Orm::TypeOrm => "Load the collections in separate queries: relationLoadStrategy: 'query' in the find options, or one find per collection in Promise.all.",
        Orm::Sequelize => "Load the collections in separate queries: separate: true on the hasMany include, or one query per collection in Promise.all.",
        Orm::MikroOrm => "Load the collections in separate queries: strategy: 'select-in' (LoadStrategy.SELECT_IN) on this find, or one populate per collection.",
    };
    format!("{} {advice} {EXCEPTION}", PRODUCT.replace("{{first}}", first).replace("{{second}}", second))
}

impl<'s> Joins<'_, '_, 's> {
    fn sites(&self, call: Node<'s>) -> Vec<JoinSite<'s>> {
        if self.is_query_builder(call) {
            return vec![self.builder_joins(call)];
        }
        let mut sites: Vec<JoinSite> = self.find_joins(call).into_iter().collect();
        sites.extend(self.include_joins(call));
        sites
    }
}

pub fn check(context: &mut Context) {
    let (Some((view, scopes)), Some(types)) = (context.estree, context.types) else { return };
    let joins_by_default = context.setting(&format!("{RULE}.joins-by-default")) != Some("false");
    let joins = Joins { scopes, types, joins_by_default };
    let mut found = Vec::new();
    for node in view.nodes().filter(|node| node.is("CallExpression")) {
        for site in joins.sites(node) {
            if let Some((first, second)) = crossed_collections(&site.joined) {
                found.push((site.node, message(site.orm, &first, &second)));
            }
        }
        if types.borrow().refused.is_some() {
            return;
        }
    }
    for (node, text) in found {
        context.report_range(RULE, node.start(), Some(node.end()), text);
    }
}
