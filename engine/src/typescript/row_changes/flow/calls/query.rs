//! What a method of a model gives.
use super::options::{is_function, select};
use crate::typescript::row_changes::flow::Flow;
use crate::typescript::row_changes::values::syntax::{argument, bare, is_true, object, property, string};
use crate::typescript::row_changes::values::{Library, Query, Selection, Value};
use oxc_ast::ast::{Argument, Expression};

/// The place of the projection and of the options among the arguments of a Mongoose query.
fn mongoose_places(method: &str) -> Option<(bool, Option<usize>, usize)> {
    Some(match method {
        "find" => (true, Some(1), 2),
        "findOne" | "findById" => (false, Some(1), 2),
        "findByIdAndUpdate" | "findOneAndUpdate" => (false, None, 2),
        "findByIdAndDelete" | "findOneAndDelete" | "findByIdAndRemove" | "findOneAndRemove" => (false, None, 1),
        _ => return None,
    })
}

fn returns_rows<'a>(arguments: &'a [Argument<'a>]) -> bool {
    let options = argument(arguments, 1).and_then(object);
    options
        .and_then(|found| property(found, "returning"))
        .is_some_and(is_true)
}

fn is_all(callee: &Expression) -> bool {
    matches!(callee, Expression::StaticMemberExpression(member) if member.property.name == "all")
}

impl<'a> Flow<'_, 'a> {
    /// A method called on a model.
    pub fn on_model(&mut self, file: usize, query: Query, method: &str, arguments: &'a [Argument<'a>]) -> Value {
        match self.world.models[query.doc.model].library {
            Library::Mongoose => self.on_mongoose(query, method, arguments),
            Library::Sequelize => self.on_sequelize(file, query, method, arguments),
        }
    }

    fn on_mongoose(&mut self, mut query: Query, method: &str, arguments: &'a [Argument<'a>]) -> Value {
        if let Some((many, projection, options)) = mongoose_places(method) {
            query.many = many;
            if let Some(fields) = projection.and_then(|place| argument(arguments, place))
                && !is_function(fields)
            {
                select(&mut query.doc.selection, fields);
            }
            if let Some(options) = argument(arguments, options) {
                self.mongoose_options(options, &mut query);
            }
            return Value::Query(query.into());
        }
        match method {
            "create" => {
                query.doc.made = true;
                let first = argument(arguments, 0);
                let many =
                    arguments.len() > 1 || first.is_some_and(|one| matches!(bare(one), Expression::ArrayExpression(_)));
                query.many = many;
                query.result()
            }
            "insertMany" => {
                query.many = true;
                query.doc.made = true;
                if let Some(options) = argument(arguments, 1) {
                    self.mongoose_options(options, &mut query);
                }
                query.result()
            }
            "hydrate" => query.result(),
            "discriminator" => Value::Unknown,
            _ => Value::Unknown,
        }
    }

    fn on_sequelize(&mut self, file: usize, mut query: Query, method: &str, arguments: &'a [Argument<'a>]) -> Value {
        let options = match method {
            "findByPk" => Some(1),
            "findOne" | "findAll" | "findAndCountAll" | "findOrCreate" | "findOrBuild" => Some(0),
            _ => None,
        };
        if let Some(options) = options.and_then(|place| argument(arguments, place)) {
            self.sequelize_options(file, options, &mut query);
        }
        let row = |query: &mut Query, many| {
            query.many = many;
            query.result()
        };
        match method {
            "findByPk" | "findOne" => row(&mut query, false),
            "findAll" => row(&mut query, true),
            "findAndCountAll" => Value::record([("rows", row(&mut query, true)), ("count", Value::Unknown)]),
            "findOrCreate" | "findOrBuild" => {
                query.doc.made = true;
                let found = row(&mut query, false);
                Value::Tuple(vec![found, Value::Plain].into())
            }
            "create" | "build" => {
                query.doc.made = true;
                row(&mut query, false)
            }
            "bulkCreate" => {
                query.doc.made = true;
                row(&mut query, true)
            }
            "unscoped" => Value::Model {
                model: query.doc.model,
                selection: Selection {
                    unscoped: true,
                    ..Selection::default()
                },
            },
            "update" if returns_rows(arguments) => Value::Tuple(vec![Value::Plain, row(&mut query, true)].into()),
            "scope" => {
                let shape = self.world.shape(query.doc.model);
                let mut selection = Selection::default();
                let hidden = argument(arguments, 0)
                    .and_then(string)
                    .and_then(|name| shape.scopes.get(name));
                match hidden {
                    Some(hidden) => selection.without.extend(hidden.iter().cloned()),
                    None => selection.unsure = true,
                }
                Value::Model {
                    model: query.doc.model,
                    selection,
                }
            }
            _ => Value::Unknown,
        }
    }

    /// The query methods called on a name that holds a query change the query.
    pub fn queried(&mut self, file: usize, symbol: oxc_semantic::SymbolId, value: Value) -> Value {
        let Value::Query(query) = value else {
            return value;
        };
        let mut query = (*query).clone();
        let project = self.project;
        let nodes = &project.files[file].nodes;
        for use_at in nodes.uses(symbol).collect::<Vec<_>>() {
            let (member_at, member) = nodes.above(use_at);
            if let oxc_ast::AstKind::CallExpression(call) = member {
                query.broken |= !is_all(&call.callee);
                continue;
            }
            let oxc_ast::AstKind::StaticMemberExpression(member) = member else {
                continue;
            };
            let (_, call) = nodes.above(member_at);
            let oxc_ast::AstKind::CallExpression(call) = call else {
                continue;
            };
            let method = member.property.name.as_str();
            if !matches!(method, "then" | "exec" | "cursor") {
                self.chained(&mut query, method, &call.arguments);
            }
        }
        Value::Query(query.into())
    }
}
