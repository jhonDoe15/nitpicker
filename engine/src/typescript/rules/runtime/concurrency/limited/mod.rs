//! `collections/limited-collections.mts`: collections that keep the calls started at once few, although the code does
//! not fix their size: a part of a list, a page of rows, a configured list, the fields of an object with a closed type.
mod config;
pub mod flushed;
mod pages;
pub mod parts;
mod short;

use crate::typescript::rules::fan_out::resolve::{Env, member_name, name_of, skipped};
use crate::typescript::rules::lookups::fixed::{Fixed, Step};
use crate::typescript::rules::support::declared::Module;
use crate::typescript::rules::support::declared::closed::has_fixed_fields;
use crate::typescript::rules::support::scope::DefKind;
use crate::typescript::rules::support::view::Node;
use std::path::Path;

const OBJECT_VIEWS: [&str; 3] = ["keys", "values", "entries"];

fn is_empty_value(node: Node) -> bool {
    (node.is("ArrayExpression") && node.list("elements").is_empty())
        || (node.is("ObjectExpression") && node.nodes("properties").is_empty())
}

fn with_default(target: Node) -> Step {
    if !target.is("LogicalExpression") || target.text("operator").as_deref() == Some("&&") {
        return Step::Done(false);
    }
    let operands = target.node("left").into_iter().chain(target.node("right"));
    Step::Next(
        operands
            .filter(|operand| !is_empty_value(skipped(*operand)))
            .map(Some)
            .collect(),
    )
}

fn viewed_object(target: Node) -> Option<Node> {
    let callee = target
        .node("callee")
        .filter(|callee| target.is("CallExpression") && callee.is("MemberExpression"))?;
    let owner = callee.node("object").filter(|owner| owner.is("Identifier"));
    let views = name_of(owner).as_deref() == Some("Object")
        && member_name(callee).is_some_and(|name| OBJECT_VIEWS.contains(&name.as_str()));
    target
        .nodes("arguments")
        .first()
        .copied()
        .filter(|_| views)
        .map(skipped)
}

/// `isLimitedCollection`, for a report on `at`.
pub struct Limited<'e, 's, 'a, 'v> {
    pub env: &'e Env<'s, 'a, 'v>,
    pub path: &'e Path,
}

impl<'a, 'v> Limited<'_, '_, 'a, 'v> {
    fn is_closed_parameter(&self, node: Node<'v>) -> bool {
        let definition = Some(node)
            .filter(|node| node.is("Identifier"))
            .and_then(|node| self.env.first_def(node));
        let name = definition
            .filter(|definition| definition.kind == DefKind::Parameter)
            .map(|definition| definition.name)
            .filter(|name| name.is("Identifier"));
        let stated = name
            .and_then(|name| name.node("typeAnnotation"))
            .and_then(|stated| stated.node("typeAnnotation"));
        stated.is_some_and(|stated| has_fixed_fields(self.module(), stated))
    }

    fn module(&self) -> Module<'_, 'a, 'v> {
        Module {
            scopes: self.env.scopes,
            path: self.path,
            imported: false,
        }
    }

    pub fn is_limited(&self, collection: Node<'v>, at: Node<'v>) -> bool {
        let fixed = Fixed { env: self.env };
        short::is_checked_size(self.env, self.module(), collection, at)
            || fixed.is_fixed_or(collection, &|target| {
                let known = parts::is_part_of_list(&fixed, self.module(), target, at)
                    || pages::is_page_of_rows(&fixed, target)
                    || config::is_config_value(self.env, target)
                    || viewed_object(target).is_some_and(|object| self.is_closed_parameter(object))
                    || short::is_tuple(self.env, self.module(), target)
                    || short::is_imported_list(self.module(), target);
                if known { Step::Done(true) } else { with_default(target) }
            })
    }
}
