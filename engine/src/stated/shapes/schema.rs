use super::{Declared, Field, Shapes, Ty, written};
use crate::typescript::ParsedFile;
use oxc_ast::ast::{
    Argument, CallExpression, Declaration, Expression, ImportDeclarationSpecifier, ObjectPropertyKind, Statement,
    TSType, VariableDeclarator,
};

const UNCHANGED: &[&str] = &[
    "min",
    "max",
    "length",
    "regex",
    "trim",
    "email",
    "url",
    "uuid",
    "cuid",
    "cuid2",
    "ulid",
    "datetime",
    "date",
    "time",
    "ip",
    "startsWith",
    "endsWith",
    "includes",
    "toLowerCase",
    "toUpperCase",
    "describe",
    "int",
    "positive",
    "negative",
    "nonnegative",
    "nonpositive",
    "finite",
    "safe",
    "multipleOf",
    "step",
    "gt",
    "gte",
    "lt",
    "lte",
    "meta",
    "openapi",
    "strict",
];

const TEXTS: &[&str] = &["string", "email", "url", "uuid", "cuid", "cuid2", "ulid"];

struct Inferred {
    ty: Ty,
    optional: bool,
}

struct Zod {
    names: Vec<String>,
}

impl Zod {
    fn library(&self, expression: &Expression) -> bool {
        matches!(expression, Expression::Identifier(name) if self.names.iter().any(|held| held == name.name.as_str()))
    }

    fn built<'e, 'a>(&self, call: &'e CallExpression<'a>) -> Option<(Option<&'e Expression<'a>>, &'e str)> {
        let Expression::StaticMemberExpression(member) = &call.callee else {
            return None;
        };
        let name = member.property.name.as_str();
        if self.library(&member.object) {
            return Some((None, name));
        }
        match &member.object {
            Expression::StaticMemberExpression(coerce)
                if coerce.property.name == "coerce" && self.library(&coerce.object) =>
            {
                Some((None, name))
            }
            receiver => Some((Some(receiver), name)),
        }
    }

    fn of(&self, expression: &Expression) -> Option<Inferred> {
        let plain = |ty| Some(Inferred { ty, optional: false });
        match expression {
            Expression::Identifier(name) => plain(Ty::Inferred(name.name.to_string())),
            Expression::CallExpression(call) => match self.built(call)? {
                (None, name) => self.started(name, &call.arguments).and_then(plain),
                (Some(receiver), name) => self.chained(self.of(receiver)?, name, &call.arguments),
            },
            _ => None,
        }
    }

    fn chained(&self, held: Inferred, name: &str, arguments: &[Argument]) -> Option<Inferred> {
        let Inferred { ty, optional } = held;
        let nullable = |ty| Ty::Union(vec![ty, Ty::Word("null")]);
        let bare = arguments.is_empty();
        match name {
            "optional" if bare => Some(Inferred { ty, optional: true }),
            "nullable" if bare => Some(Inferred {
                ty: nullable(ty),
                optional,
            }),
            "nullish" if bare => Some(Inferred {
                ty: nullable(ty),
                optional: true,
            }),
            "array" if bare && !optional => Some(Inferred {
                ty: Ty::Array(Box::new(ty)),
                optional,
            }),
            "superRefine" => Some(Inferred { ty, optional }),
            "refine" if !narrows(arguments, &ty) => Some(Inferred { ty, optional }),
            name if UNCHANGED.contains(&name) => Some(Inferred { ty, optional }),
            _ => None,
        }
    }

    fn item(&self, argument: Option<&Argument>) -> Option<Ty> {
        let held = self.of(argument?.as_expression()?)?;
        (!held.optional).then_some(held.ty)
    }

    fn started(&self, name: &str, arguments: &[Argument]) -> Option<Ty> {
        let first = arguments.first();
        let expression = first.and_then(Argument::as_expression);
        match name {
            name if TEXTS.contains(&name) => Some(Ty::Word("string")),
            "number" | "int" => Some(Ty::Word("number")),
            "boolean" => Some(Ty::Word("boolean")),
            "bigint" => Some(Ty::Word("bigint")),
            "date" => Some(Ty::Word("Date")),
            "literal" => constant(expression?),
            "enum" | "nativeEnum" => match expression? {
                Expression::Identifier(values) => Some(Ty::Elements(values.name.to_string())),
                Expression::ArrayExpression(values) => values
                    .elements
                    .iter()
                    .map(|value| value.as_expression().and_then(constant))
                    .collect::<Option<_>>()
                    .map(Ty::Union),
                _ => None,
            },
            "array" => Some(Ty::Array(Box::new(self.item(first)?))),
            "record" if arguments.len() == 2 => {
                (self.item(first)? == Ty::Word("string")).then_some(())?;
                Some(Ty::Record(Box::new(self.item(arguments.get(1))?)))
            }
            "union" => match expression? {
                Expression::ArrayExpression(members) => members
                    .elements
                    .iter()
                    .map(|member| {
                        self.of(member.as_expression()?)
                            .filter(|held| !held.optional)
                            .map(|held| held.ty)
                    })
                    .collect::<Option<_>>()
                    .map(Ty::Union),
                _ => None,
            },
            "object" | "strictObject" => self.fields(expression?).map(Ty::Object),
            _ => None,
        }
    }

    fn fields(&self, expression: &Expression) -> Option<Vec<Field>> {
        let Expression::ObjectExpression(object) = expression else {
            return None;
        };
        object
            .properties
            .iter()
            .map(|property| {
                let ObjectPropertyKind::ObjectProperty(property) = property else {
                    return None;
                };
                let name = written::key(&property.key).filter(|_| !property.computed && !property.method)?;
                let held = self.of(&property.value)?;
                Some(Field {
                    name,
                    optional: held.optional,
                    ty: held.ty,
                })
            })
            .collect()
    }

    fn rooted(&self, expression: &Expression) -> bool {
        match expression {
            Expression::CallExpression(call) => self.rooted(&call.callee),
            Expression::StaticMemberExpression(member) => self.library(&member.object) || self.rooted(&member.object),
            _ => false,
        }
    }

    fn declared(&self, declarator: &VariableDeclarator) -> Option<Vec<Field>> {
        if declarator.type_annotation.is_some() {
            return None;
        }
        match self.of(declarator.init.as_ref()?)? {
            Inferred {
                ty: Ty::Object(fields),
                optional: false,
            } => Some(fields),
            _ => None,
        }
    }
}

fn constant(expression: &Expression) -> Option<Ty> {
    match expression {
        Expression::StringLiteral(text) => text.value.as_str().map(|text| Ty::Literal(format!("s:{text}"))),
        Expression::NumericLiteral(number) => Some(Ty::Literal(format!("n:{}", number.value))),
        Expression::BooleanLiteral(boolean) => Some(Ty::Literal(format!("b:{}", boolean.value))),
        Expression::Identifier(name) => Some(Ty::Typeof(name.name.to_string())),
        _ => None,
    }
}

fn narrows(arguments: &[Argument], checked: &Ty) -> bool {
    let annotation = match arguments.first().and_then(Argument::as_expression) {
        Some(Expression::ArrowFunctionExpression(check)) => check.return_type.as_ref(),
        Some(Expression::FunctionExpression(check)) => check.return_type.as_ref(),
        _ => return true,
    };
    match annotation {
        Some(written) => !matches!(written.type_annotation, TSType::TSBooleanKeyword(_)),
        None => !matches!(checked, Ty::Object(_)),
    }
}

fn zod(file: &ParsedFile) -> Zod {
    let names = file
        .program
        .body
        .iter()
        .filter_map(|statement| match statement {
            Statement::ImportDeclaration(import) => Some(import),
            _ => None,
        })
        .filter(|import| {
            import
                .source
                .value
                .as_str()
                .is_some_and(|from| from == "zod" || from.starts_with("zod/"))
        })
        .flat_map(|import| import.specifiers.iter().flatten())
        .filter_map(|specifier| match specifier {
            ImportDeclarationSpecifier::ImportSpecifier(named) if named.imported.name() != "z" => None,
            other => Some(other.local().name.to_string()),
        })
        .collect();
    Zod { names }
}

fn exports(file: &ParsedFile) -> Vec<String> {
    file.program
        .body
        .iter()
        .filter_map(|statement| match statement {
            Statement::ExportNamedDeclaration(export) => Some(&export.specifiers),
            _ => None,
        })
        .flatten()
        .filter(|specifier| specifier.local.name() == specifier.exported.name())
        .map(|specifier| specifier.local.name().to_string())
        .collect()
}

pub fn read(file: &ParsedFile, place: &dyn Fn(u32) -> (usize, usize), shapes: &mut Shapes) {
    let zod = zod(file);
    let listed = exports(file);
    for statement in &file.program.body {
        let (declaration, exported) = match statement {
            Statement::ExportDeclaration(export) => (Some(&export.declaration), true),
            other => (other.as_declaration(), false),
        };
        let Some(Declaration::VariableDeclaration(constants)) = declaration else {
            continue;
        };
        for declarator in constants.declarations.iter().filter(|_| constants.kind.is_const()) {
            let Some(name) = declarator.id.get_identifier_name() else {
                continue;
            };
            let Some(built) = declarator.init.as_ref().filter(|built| zod.rooted(built)) else {
                continue;
            };
            if zod.of(built).is_some_and(|held| !held.optional) {
                shapes.required.push(name.to_string());
            }
            if let Some(fields) = zod.declared(declarator) {
                let (line, column) = place(declarator.span.start);
                let exported = exported || listed.iter().any(|held| held == name.as_str());
                shapes.schemas.push(Declared {
                    name: name.to_string(),
                    fields,
                    line,
                    column,
                    exported,
                });
            }
        }
    }
}
