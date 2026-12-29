use super::Walk;
use crate::typescript::skipped_month::names;
use crate::typescript::skipped_month::paths::repeats;
use crate::typescript::skipped_month::start::variable::called;
use oxc_ast::AstKind;
use oxc_ast::ast::{BinaryExpression, CallExpression, Expression};
use oxc_semantic::NodeId;
use oxc_span::{GetSpan, Span};

const FILTERS: [&str; 22] = [
    "gte", "lte", "gt", "lt", "$gte", "$lte", "$gt", "$lt", "where", "filter", "filters", "query", "params", "$match",
    "between", "mindate", "maxdate", "min", "max", "before", "after", "search",
];
const COMPARISONS: [&str; 24] = [
    "isAfter",
    "isBefore",
    "gte",
    "lte",
    "gt",
    "lt",
    "between",
    "Between",
    "MoreThan",
    "LessThan",
    "MoreThanOrEqual",
    "LessThanOrEqual",
    "where",
    "andWhere",
    "orWhere",
    "whereBetween",
    "startAt",
    "endAt",
    "startAfter",
    "endBefore",
    "greaterThan",
    "lessThan",
    "isWithinInterval",
    "differenceInDays",
];
const SAVES: [&str; 14] = [
    "create",
    "insert",
    "update",
    "upsert",
    "save",
    "set",
    "add",
    "values",
    "insertone",
    "updateone",
    "createmany",
    "findoneandupdate",
    "findbyidandupdate",
    "push",
];

pub fn is_filter(name: &str) -> bool {
    FILTERS.contains(&name.to_ascii_lowercase().as_str())
}

pub fn is_comparison(name: &str) -> bool {
    COMPARISONS.contains(&name)
}

impl<'b> Walk<'_, '_, 'b> {
    pub fn compared(&mut self, id: NodeId, binary: &'b BinaryExpression<'b>, here: Span) {
        if binary.operator.is_arithmetic() {
            self.after.escaped = true;
            return;
        }
        if !binary.operator.is_compare() {
            return;
        }
        let other = if binary.left.span().contains_inclusive(here) {
            &binary.right
        } else {
            &binary.left
        };
        self.after.rough |= !self.is_own_loop(id) && self.is_data(other);
    }

    fn is_own_loop(&self, id: NodeId) -> bool {
        let Some((step, _)) = self.step else { return false };
        repeats(self.dates.nodes, step, None).is_some_and(|around| around.contains_inclusive(self.here(id)))
    }

    fn is_data(&self, other: &'b Expression<'b>) -> bool {
        self.dates.nodes.within(other.span()).any(|(id, kind)| match kind {
            AstKind::StaticMemberExpression(member) => !matches!(self.dates.nodes.above(id).1,
                AstKind::CallExpression(call) if call.callee.span().contains_inclusive(member.span)),
            AstKind::ComputedMemberExpression(_) => true,
            AstKind::IdentifierReference(name) => {
                self.dates.nodes.symbol(name).is_some_and(|symbol| self.is_item(symbol))
            }
            _ => false,
        })
    }

    fn is_item(&self, symbol: oxc_semantic::SymbolId) -> bool {
        let nodes = self.dates.nodes;
        match nodes.declaration(symbol) {
            AstKind::FormalParameter(parameter) => {
                let function = nodes.function(parameter.node_id.get());
                function.is_some_and(|function| matches!(nodes.above(function).1, AstKind::CallExpression(_)))
            }
            AstKind::VariableDeclarator(variable) => {
                let value = variable.init.as_ref();
                value.is_some_and(|value| {
                    nodes.within(value.span()).any(|(_, kind)| match kind {
                        AstKind::IdentifierReference(name) => nodes.symbol(name).is_some_and(|inner| {
                            inner != symbol
                                && matches!(nodes.declaration(inner), AstKind::FormalParameter(parameter)
                                    if nodes.function(parameter.node_id.get()).is_some_and(|function| matches!(
                                        nodes.above(function).1, AstKind::CallExpression(_))))
                        }),
                        _ => false,
                    })
                })
            }
            _ => false,
        }
    }

    pub fn saved(&mut self, call: &'b CallExpression<'b>) {
        if called(call).is_some_and(|name| SAVES.contains(&name.to_ascii_lowercase().as_str())) {
            self.after.saved.push(call.span);
        }
    }

    pub fn is_given_day(&self, call: &'b CallExpression<'b>, here: Span) -> bool {
        call.arguments
            .iter()
            .filter_map(|argument| argument.as_expression())
            .any(|argument| {
                !argument.span().contains_inclusive(here)
                    && self.dates.nodes.within(argument.span()).any(|(_, kind)| match kind {
                        AstKind::IdentifierReference(name) => names::is_day(name.name.as_str()),
                        AstKind::StaticMemberExpression(member) => {
                            names::is_day(member.property.name.as_str())
                                || ["getDate", "getUTCDate"].contains(&member.property.name.as_str())
                        }
                        _ => false,
                    })
            })
    }
}
