//! `no-multiple-collection-joins`: two or more to-many relations joined into one query (TypeORM find `relations`
//! and query builder joins, Sequelize `include`, MikroORM joined `populate`), so the rows multiply.
mod find_options;
mod fixes;
mod query_builders;
mod relation_types;
mod sequelize_includes;

use crate::typescript::rules::Context;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use fixes::join_strategy_fix;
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

/// What the project's MikroORM driver and config say about a find.
#[derive(Clone, Copy, PartialEq)]
pub enum LoadStrategy {
    Joined,
    /// The MongoDB driver, which loads each collection by itself whatever a find or the config asks.
    NeverJoined,
    /// The config names no strategy, so the MikroORM version decides.
    VersionDefault,
    /// The config names a strategy that loads each collection by itself, or one that cannot be read, or the project
    /// has several drivers.
    NotJoined,
}

impl LoadStrategy {
    fn from_setting(setting: Option<&str>) -> Self {
        match setting {
            Some("joined") => Self::Joined,
            Some("never-joined") => Self::NeverJoined,
            Some("version-default") | None => Self::VersionDefault,
            Some(_) => Self::NotJoined,
        }
    }
}

pub struct Joins<'c, 'a, 's> {
    pub scopes: &'c Scopes<'a, 's>,
    pub types: &'c RefCell<Types>,
    pub load_strategy: LoadStrategy,
}

fn message(orm: Orm, first: &str, second: &str) -> String {
    let advice = match orm {
        Orm::TypeOrm => {
            "Load the collections in separate queries: relationLoadStrategy: 'query' in the find options, or one find per collection in Promise.all."
        }
        Orm::Sequelize => {
            "Load the collections in separate queries: separate: true on the hasMany include, or one query per collection in Promise.all."
        }
        Orm::MikroOrm => {
            "Load the collections in separate queries: strategy: 'select-in' (LoadStrategy.SELECT_IN) on this find, or one populate per collection."
        }
    };
    format!(
        "{} {advice} {EXCEPTION}",
        PRODUCT.replace("{{first}}", first).replace("{{second}}", second)
    )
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
    let (Some((view, scopes)), Some(types)) = (context.estree, context.types) else {
        return;
    };
    let load_strategy = LoadStrategy::from_setting(context.setting(&format!("{RULE}.load-strategy")));
    let joins = Joins {
        scopes,
        types,
        load_strategy,
    };
    let mut found = Vec::new();
    for node in view.nodes().filter(|node| node.is("CallExpression")) {
        for site in joins.sites(node) {
            if let Some((first, second)) = crossed_collections(&site.joined) {
                let fixes = join_strategy_fix(context, &joins, &site, node);
                found.push((site.node, message(site.orm, &first, &second), fixes));
            }
        }
        if types.borrow().refused.is_some() {
            return;
        }
    }
    for (node, text, fixes) in found {
        context.report_fixing(RULE, (node.start(), Some(node.end())), text, &fixes);
    }
}
