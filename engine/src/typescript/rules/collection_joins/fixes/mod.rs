//! `joinStrategyFix` (`fixes/queries/joins/join-strategy-fix.mts`): the option that loads the joined collections in
//! queries of their own.
mod associations;
mod mikro_orm;
mod options;
mod sequelize;
mod typeorm;

use super::{JoinSite, Joins, Orm};
use crate::typescript::rules::Context;
use crate::typescript::rules::support::fixes::Fixes;
use crate::typescript::rules::support::view::Node;

/// A joined query: the call, what it joins, and the object literal that holds its options.
#[derive(Clone, Copy)]
pub struct Query<'q, 'v> {
    pub call: Node<'v>,
    pub join: &'q JoinSite<'v>,
    pub options: Node<'v>,
}

impl Query<'_, '_> {
    /// The options are written in the call.
    fn has_own_options(&self) -> bool {
        self.call.nodes("arguments").contains(&self.options)
    }

    /// The first names of the joined paths.
    fn relations(&self) -> Vec<&str> {
        let paths = self.join.joined.0.iter();
        paths.filter_map(|(path, _)| path.split('.').next()).collect()
    }
}

pub fn join_strategy_fix<'v>(
    context: &Context,
    joins: &Joins<'_, '_, 'v>,
    join: &JoinSite<'v>,
    call: Node<'v>,
) -> Fixes {
    let options = join.node;
    if !options.is("ObjectExpression") {
        return Fixes::default();
    }
    let query = Query { call, join, options };
    let types = joins.types;
    match join.orm {
        Orm::TypeOrm => Fixes::suggestion("queryStrategy", typeorm::strategy_fix(context, types, query)),
        Orm::MikroOrm => Fixes::suggestion("selectIn", mikro_orm::strategy_fix(context, types, query)),
        Orm::Sequelize => Fixes::suggesting("separate", sequelize::separate_fix(context, joins, query)),
    }
}
