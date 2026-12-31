//! What the arguments and chained methods of a query do to its rows.
use crate::typescript::row_changes::flow::Flow;
use crate::typescript::row_changes::models::sequelize::excluded;
use crate::typescript::row_changes::values::syntax::{
    argument, bare, entries, is_false, is_true, object, property, string, strings,
};
use crate::typescript::row_changes::values::{Query, Selection, Value};
use oxc_ast::ast::{Argument, Expression, ObjectExpression};
use std::collections::BTreeSet;

/// The methods of a query that leave its rows as they are.
const KEEPING: [&str; 24] = [
    "sort",
    "limit",
    "skip",
    "where",
    "equals",
    "in",
    "nin",
    "collation",
    "session",
    "maxTimeMS",
    "hint",
    "read",
    "orFail",
    "catch",
    "finally",
    "allowDiskUse",
    "comment",
    "and",
    "or",
    "gt",
    "lt",
    "gte",
    "lte",
    "ne",
];

pub fn select(selection: &mut Selection, fields: &Expression) {
    let mut only = BTreeSet::new();
    let words: Vec<&str> = match bare(fields) {
        Expression::StringLiteral(text) => text.value.as_str().unwrap_or_default().split_whitespace().collect(),
        Expression::ArrayExpression(_) => match strings(fields) {
            Some(words) => words,
            None => return selection.unsure = true,
        },
        Expression::ObjectExpression(found) => {
            let (found, open) = entries(found);
            selection.unsure |= open;
            for (name, value) in found {
                let out = is_false(value) || matches!(bare(value), Expression::NumericLiteral(n) if n.value == 0.0);
                if out {
                    selection.without.insert(name.to_string());
                } else {
                    only.insert(name.to_string());
                }
            }
            Vec::new()
        }
        Expression::NullLiteral(_) => return,
        Expression::Identifier(name) if name.name == "undefined" => return,
        _ => return selection.unsure = true,
    };
    for word in words {
        if let Some(name) = word.strip_prefix('-') {
            selection.without.insert(name.to_string());
        } else if let Some(name) = word.strip_prefix('+') {
            selection.with.insert(name.to_string());
        } else {
            only.insert(word.to_string());
        }
    }
    if !only.is_empty() {
        selection.only.get_or_insert_default().extend(only);
    }
}

pub(super) fn is_function(value: &Expression) -> bool {
    matches!(
        bare(value),
        Expression::FunctionExpression(_) | Expression::ArrowFunctionExpression(_)
    )
}

impl<'a> Flow<'_, 'a> {
    pub(super) fn mongoose_options(&mut self, options: &'a Expression<'a>, query: &mut Query) {
        if is_function(options) || matches!(bare(options), Expression::NullLiteral(_)) {
            return;
        }
        let Some(found) = object(options) else {
            query.broken = true;
            return;
        };
        let (found, open) = entries(found);
        query.broken |= open;
        for (name, value) in found {
            match name {
                "lean" => query.lean = !is_false(value),
                "includeResultMetadata" | "rawResult" => query.broken = !is_false(value),
                "projection" | "fields" | "select" => select(&mut query.doc.selection, value),
                "populate" => self.populate(value, None, query),
                _ => {}
            }
        }
    }

    /// `populate('team', '-secret')`, `populate({ path: 'owner' })` or a list of them.
    pub fn populate(&mut self, what: &'a Expression<'a>, fields: Option<&'a Expression<'a>>, query: &mut Query) {
        if let Some(found) = object(what) {
            let Some(path) = property(found, "path").and_then(string) else {
                return;
            };
            let mut selection = Selection::default();
            if let Some(fields) = property(found, "select") {
                select(&mut selection, fields);
            }
            query.lean |= property(found, "options")
                .and_then(object)
                .and_then(|options| property(options, "lean"))
                .is_some_and(is_true);
            query.doc.populated.insert(path.to_string(), selection);
        } else if let Expression::ArrayExpression(array) = bare(what) {
            for one in array.elements.iter().filter_map(|element| element.as_expression()) {
                self.populate(one, None, query);
            }
        } else if let Some(paths) = string(what) {
            let mut selection = Selection::default();
            if let Some(fields) = fields {
                select(&mut selection, fields);
            }
            for path in paths.split_whitespace() {
                query.doc.populated.insert(path.to_string(), selection.clone());
            }
        }
    }

    /// What a query method does to a query.
    pub fn chained(&mut self, query: &mut Query, method: &str, arguments: &'a [Argument<'a>]) {
        let first = argument(arguments, 0);
        match method {
            "lean" => query.lean = !first.is_some_and(is_false),
            "select" | "projection" => match first {
                Some(fields) => select(&mut query.doc.selection, fields),
                None => query.doc.selection.unsure = true,
            },
            "populate" => {
                if let Some(what) = first {
                    self.populate(what, argument(arguments, 1), query);
                }
            }
            "setOptions" => match first {
                Some(options) => self.mongoose_options(options, query),
                None => query.broken = true,
            },
            "exec" | "cursor" => query.many |= method == "cursor",
            method if KEEPING.contains(&method) => {}
            _ => query.broken = true,
        }
    }

    fn include(&mut self, file: usize, include: &'a Expression<'a>, query: &mut Query) {
        if let Expression::ArrayExpression(array) = bare(include) {
            for one in array.elements.iter().filter_map(|element| element.as_expression()) {
                self.include(file, one, query);
            }
            return;
        }
        if let Some(name) = string(include) {
            query.doc.populated.insert(name.to_string(), Selection::default());
            return;
        }
        let found = object(include);
        let model = found.and_then(|found| property(found, "model")).unwrap_or(include);
        let target = match self.eval(file, model) {
            Value::Model { model, .. } => Some(model),
            _ => None,
        };
        let mut selection = Selection::default();
        if let Some(found) = found {
            self.attributes(found, &mut selection);
        }
        let alias = found
            .and_then(|found| property(found, "as"))
            .and_then(string)
            .map(str::to_string);
        let association = found
            .and_then(|found| property(found, "association"))
            .and_then(string)
            .map(str::to_string);
        let names: Vec<String> = alias.or(association).map_or_else(
            || {
                let shape = self.world.shape(query.doc.model);
                let fits = shape.fields.iter().filter(|(_, field)| {
                    use crate::typescript::row_changes::models::Field::Association;
                    matches!(field, Association { model, .. } if Some(*model) == target)
                });
                fits.map(|(name, _)| name.clone()).collect()
            },
            |name| vec![name],
        );
        for name in names {
            query.doc.populated.insert(name, selection.clone());
        }
    }

    fn attributes(&mut self, options: &'a ObjectExpression<'a>, selection: &mut Selection) {
        let Some(attributes) = property(options, "attributes") else {
            return;
        };
        if let Some(only) = strings(attributes) {
            selection.only = Some(only.into_iter().map(str::to_string).collect());
        } else if let Some(without) = excluded(options) {
            selection.without.extend(without);
        } else {
            selection.unsure = true;
        }
    }

    pub(super) fn sequelize_options(&mut self, file: usize, options: &'a Expression<'a>, query: &mut Query) {
        if matches!(bare(options), Expression::NullLiteral(_)) {
            return;
        }
        let Some(found) = object(options) else {
            query.broken = true;
            return;
        };
        query.broken |= entries(found).1;
        if let Some(raw) = property(found, "raw") {
            query.lean |= !is_false(raw);
        }
        self.attributes(found, &mut query.doc.selection);
        if let Some(include) = property(found, "include") {
            self.include(file, include, query);
        }
    }
}
