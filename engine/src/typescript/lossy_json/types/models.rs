//! Types that a library derives from a description: Prisma models, Drizzle tables and Zod schemas.
use super::Reading;
use crate::typescript::lossy_json::project::declared_in;
use crate::typescript::row_fetches::find::Module;
use crate::typescript::rules::io_loops::batch::orm::prisma::{PrismaSchema, parse_schema};
use oxc_ast::ast::{
    Argument, CallExpression, Expression, ObjectExpression, ObjectPropertyKind, PropertyKey, TSType, TSTypeName,
    TSTypeParameterInstantiation, TSTypeQuery, TSTypeQueryExprName,
};
use std::path::Path;

const TABLES: [&str; 4] = ["pgTable", "mysqlTable", "sqliteTable", "table"];

fn prisma(module: Module) -> Option<PrismaSchema> {
    let folders = Path::new(module.path).ancestors().skip(1);
    let mut places = folders.flat_map(|folder| [folder.join("prisma/schema.prisma"), folder.join("schema.prisma")]);
    parse_schema(&places.find(|place| place.is_file())?)
}

fn column_kind(kind: &str) -> Option<&'static str> {
    match kind {
        "DateTime" => Some("Date"),
        "Decimal" => Some("Decimal"),
        "BigInt" => Some("bigint"),
        "Bytes" => Some("Uint8Array"),
        _ => None,
    }
}

/// The calls of a builder chain such as `z.coerce.date().nullable()`, the first first.
fn chain<'b>(value: &'b Expression<'b>) -> Vec<(&'b str, &'b CallExpression<'b>)> {
    let mut calls = Vec::new();
    let mut next = value;
    while let Expression::CallExpression(call) = next.get_inner_expression() {
        match call.callee.get_inner_expression() {
            Expression::Identifier(name) => {
                calls.push((name.name.as_str(), &**call));
                break;
            }
            Expression::StaticMemberExpression(member) => {
                calls.push((member.property.name.as_str(), &**call));
                next = &member.object;
            }
            _ => break,
        }
    }
    calls.reverse();
    calls
}

fn mode<'b>(call: &'b CallExpression<'b>) -> Option<&'b str> {
    call.arguments.iter().find_map(|argument| match argument {
        Argument::ObjectExpression(options) => {
            let Some(Expression::StringLiteral(mode)) = property(options, "mode") else {
                return None;
            };
            mode.value.as_str()
        }
        _ => None,
    })
}

pub fn property<'b>(object: &'b ObjectExpression<'b>, name: &str) -> Option<&'b Expression<'b>> {
    object.properties.iter().find_map(|each| match each {
        ObjectPropertyKind::ObjectProperty(found) => {
            matches!(&found.key, PropertyKey::StaticIdentifier(key) if key.name == name).then_some(&found.value)
        }
        ObjectPropertyKind::SpreadProperty(_) => None,
    })
}

fn entries<'b>(object: &'b ObjectExpression<'b>) -> impl Iterator<Item = (&'b str, &'b Expression<'b>)> {
    object.properties.iter().filter_map(|each| match each {
        ObjectPropertyKind::ObjectProperty(found) => match &found.key {
            PropertyKey::StaticIdentifier(key) => Some((key.name.as_str(), &found.value)),
            _ => None,
        },
        ObjectPropertyKind::SpreadProperty(_) => None,
    })
}

impl Reading {
    /// A model imported from the Prisma client, or a `InferSelectModel` of a Drizzle table.
    pub(super) fn library_type(
        &mut self,
        module: Module,
        name: &str,
        arguments: Option<&TSTypeParameterInstantiation>,
    ) -> bool {
        let Some((source, exported)) = module.import(name) else {
            return false;
        };
        if source == "@prisma/client" {
            self.model(module, exported);
            return true;
        }
        if source.starts_with("drizzle-orm") && matches!(exported, "InferSelectModel" | "InferInsertModel") {
            if let Some(TSType::TSTypeQuery(query)) = arguments.and_then(|arguments| arguments.params.first())
                && let TSTypeQueryExprName::IdentifierReference(table) = &query.expr_name
            {
                self.table(module, &table.name);
            }
            return true;
        }
        false
    }

    fn model(&mut self, module: Module, name: &str) {
        let Some(schema) = prisma(module) else { return };
        let Some(fields) = schema.models.get(name) else {
            return;
        };
        let mut lost: Vec<(&String, &'static str)> = fields
            .iter()
            .filter_map(|(field, found)| column_kind(&found.kind).map(|kind| (field, kind)))
            .collect();
        lost.sort();
        for (field, kind) in lost {
            self.path.push(field.clone());
            self.add(kind);
            self.path.pop();
        }
    }

    /// `typeof table.$inferSelect`.
    pub(super) fn queried(&mut self, module: Module, query: &TSTypeQuery) {
        let TSTypeQueryExprName::QualifiedName(qualified) = &query.expr_name else {
            return;
        };
        if let TSTypeName::IdentifierReference(table) = &qualified.left
            && matches!(qualified.right.name.as_str(), "$inferSelect" | "$inferInsert")
        {
            self.table(module, &table.name);
        }
    }

    fn table(&mut self, module: Module, name: &str) {
        declared_in(module, name, &mut |_, found| {
            let Some(Expression::CallExpression(call)) = found.value().map(Expression::get_inner_expression) else {
                return;
            };
            let called = match &call.callee {
                Expression::Identifier(name) => name.name.as_str(),
                Expression::StaticMemberExpression(member) => member.property.name.as_str(),
                _ => return,
            };
            let columns = call.arguments.get(1).and_then(Argument::as_expression);
            let Some(Expression::ObjectExpression(columns)) = columns.filter(|_| TABLES.contains(&called)) else {
                return;
            };
            for (column, value) in entries(columns) {
                let chain = chain(value);
                let Some((builder, first)) = chain.first() else {
                    continue;
                };
                let kind = match (*builder, mode(first)) {
                    ("timestamp" | "datetime", None | Some("date")) => Some("Date"),
                    ("date", Some("date")) | ("integer", Some("timestamp" | "timestamp_ms")) => Some("Date"),
                    ("bigint", Some("bigint")) => Some("bigint"),
                    _ => None,
                };
                if let Some(kind) = kind {
                    self.path.push(column.to_string());
                    self.add(kind);
                    self.path.pop();
                }
            }
        });
    }

    /// `z.infer<typeof schema>`.
    pub(super) fn schema_type(
        &mut self,
        module: Module,
        left: &str,
        right: &str,
        arguments: Option<&TSTypeParameterInstantiation>,
    ) -> bool {
        let zod = module
            .import(left)
            .is_some_and(|(source, _)| source == "zod" || source.starts_with("zod/"));
        if !zod || !matches!(right, "infer" | "output" | "TypeOf") {
            return zod;
        }
        if let Some(TSType::TSTypeQuery(query)) = arguments.and_then(|arguments| arguments.params.first())
            && let TSTypeQueryExprName::IdentifierReference(schema) = &query.expr_name
        {
            declared_in(module, &schema.name, &mut |_, found| {
                if let Some(value) = found.value() {
                    self.schema(value, 0);
                }
            });
        }
        true
    }

    fn schema(&mut self, value: &Expression, depth: usize) {
        let chain = chain(value);
        let changed = chain
            .iter()
            .any(|(name, _)| matches!(*name, "transform" | "pipe" | "preprocess"));
        if changed || depth > super::MAX_DEPTH {
            return;
        }
        for (name, call) in chain {
            let first = call.arguments.first().and_then(Argument::as_expression);
            match name {
                "date" if call.arguments.len() <= 1 && !matches!(first, Some(Expression::StringLiteral(_))) => {
                    return self.add("Date");
                }
                "bigint" => return self.add("bigint"),
                "set" => return self.add("Set"),
                "map" => return self.add("Map"),
                "array" => {
                    if let Some(inner) = first {
                        self.schema(inner, depth + 1);
                    }
                }
                "object" | "strictObject" | "looseObject" => {
                    if let Some(Expression::ObjectExpression(shape)) = first {
                        for (member, inner) in entries(shape) {
                            self.path.push(member.to_string());
                            self.schema(inner, depth + 1);
                            self.path.pop();
                        }
                    }
                }
                _ => {}
            }
        }
    }
}
