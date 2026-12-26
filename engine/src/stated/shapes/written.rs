use super::{Declared, Field, Imported, Shapes, Ty};
use crate::typescript::ParsedFile;
use oxc_ast::ast::{
    BindingPattern, Declaration, ImportDeclarationSpecifier, PropertyKey, Statement, TSLiteral, TSSignature, TSType,
    TSTypeName, TSTypeQueryExprName, TSTypeReference,
};
use oxc_ast_visit::{Visit, walk};

pub fn key(key: &PropertyKey) -> Option<String> {
    match key {
        PropertyKey::StaticIdentifier(name) => Some(name.name.to_string()),
        PropertyKey::StringLiteral(name) => name.value.as_str().map(String::from),
        _ => None,
    }
}

fn reference<'r>(written: &'r TSTypeReference) -> Option<&'r str> {
    match &written.type_name {
        TSTypeName::IdentifierReference(name) => Some(name.name.as_str()),
        _ => None,
    }
}

fn queried(ty: &TSType) -> Option<String> {
    match ty {
        TSType::TSParenthesizedType(inner) => queried(&inner.type_annotation),
        TSType::TSTypeQuery(query) if query.type_arguments.is_none() => match &query.expr_name {
            TSTypeQueryExprName::IdentifierReference(name) => Some(name.name.to_string()),
            _ => None,
        },
        _ => None,
    }
}

fn inferred(written: &TSTypeReference) -> Option<Ty> {
    let TSTypeName::QualifiedName(name) = &written.type_name else {
        return None;
    };
    let held = matches!(name.right.name.as_str(), "infer" | "output" | "TypeOf");
    let only = written
        .type_arguments
        .as_ref()
        .filter(|arguments| held && arguments.params.len() == 1)?;
    queried(&only.params[0]).map(Ty::Inferred)
}

fn referenced(written: &TSTypeReference) -> Option<Ty> {
    let Some(name) = reference(written) else {
        return inferred(written);
    };
    let arguments = written
        .type_arguments
        .as_ref()
        .map_or(&[][..], |held| held.params.as_slice());
    match (name, arguments) {
        ("Array", [item]) => Some(Ty::Array(Box::new(of(item)?))),
        ("Record", [TSType::TSStringKeyword(_), value]) => Some(Ty::Record(Box::new(of(value)?))),
        (_, []) => Some(Ty::Named(name.to_string())),
        _ => None,
    }
}

fn literal(value: &TSLiteral) -> Option<Ty> {
    match value {
        TSLiteral::StringLiteral(text) => text.value.as_str().map(|text| Ty::Literal(format!("s:{text}"))),
        TSLiteral::NumericLiteral(number) => Some(Ty::Literal(format!("n:{}", number.value))),
        TSLiteral::BooleanLiteral(boolean) => Some(Ty::Literal(format!("b:{}", boolean.value))),
        _ => None,
    }
}

pub fn of(ty: &TSType) -> Option<Ty> {
    match ty {
        TSType::TSStringKeyword(_) => Some(Ty::Word("string")),
        TSType::TSNumberKeyword(_) => Some(Ty::Word("number")),
        TSType::TSBooleanKeyword(_) => Some(Ty::Word("boolean")),
        TSType::TSBigIntKeyword(_) => Some(Ty::Word("bigint")),
        TSType::TSNullKeyword(_) => Some(Ty::Word("null")),
        TSType::TSUndefinedKeyword(_) => Some(Ty::Word("undefined")),
        TSType::TSLiteralType(written) => literal(&written.literal),
        TSType::TSParenthesizedType(inner) => of(&inner.type_annotation),
        TSType::TSArrayType(array) => Some(Ty::Array(Box::new(of(&array.element_type)?))),
        TSType::TSUnionType(union) => union.types.iter().map(of).collect::<Option<_>>().map(Ty::Union),
        TSType::TSTypeReference(written) => referenced(written),
        TSType::TSTypeQuery(_) => queried(ty).map(Ty::Typeof),
        TSType::TSIndexedAccessType(access) if matches!(access.index_type, TSType::TSNumberKeyword(_)) => {
            queried(&access.object_type).map(Ty::Elements)
        }
        TSType::TSTypeLiteral(object) => fields(&object.members).map(Ty::Object),
        _ => None,
    }
}

fn fields(members: &[TSSignature]) -> Option<Vec<Field>> {
    members
        .iter()
        .map(|member| match member {
            TSSignature::TSPropertySignature(property) if !property.computed && !property.readonly => Some(Field {
                name: key(&property.key)?,
                optional: property.optional,
                ty: of(&property.type_annotation.as_ref()?.type_annotation)?,
            }),
            _ => None,
        })
        .collect()
}

struct Checked<'s>(&'s mut Vec<String>, bool);

impl<'a> Visit<'a> for Checked<'_> {
    fn visit_ts_type_reference(&mut self, written: &TSTypeReference<'a>) {
        let name = match &written.type_name {
            TSTypeName::IdentifierReference(name) => name.name.as_str(),
            TSTypeName::QualifiedName(name) => name.right.name.as_str(),
            TSTypeName::ThisExpression(_) => "",
        };
        let outer = self.1;
        if self.1 {
            self.0.push(name.to_string());
        }
        self.1 = outer || matches!(name, "ZodType" | "ZodSchema" | "Schema");
        walk::walk_ts_type_reference(self, written);
        self.1 = outer;
    }
}

fn imports(statement: &Statement, shapes: &mut Shapes) {
    let Statement::ImportDeclaration(import) = statement else {
        return;
    };
    let Some(module) = import.source.value.as_str() else {
        return;
    };
    for specifier in import.specifiers.iter().flatten() {
        let name = match specifier {
            ImportDeclarationSpecifier::ImportSpecifier(named) => named.imported.name().to_string(),
            _ => "*".to_string(),
        };
        let local = specifier.local().name.to_string();
        shapes.imports.push(Imported {
            local,
            module: module.to_string(),
            name,
        });
    }
}

fn locals(declaration: &Declaration) -> Vec<String> {
    let one = |name: &str| vec![name.to_string()];
    match declaration {
        Declaration::TSTypeAliasDeclaration(alias) => one(alias.id.name.as_str()),
        Declaration::TSInterfaceDeclaration(interface) => one(interface.id.name.as_str()),
        Declaration::TSEnumDeclaration(declared) => one(declared.id.name.as_str()),
        Declaration::ClassDeclaration(class) => class.id.iter().map(|id| id.name.to_string()).collect(),
        Declaration::FunctionDeclaration(function) => function.id.iter().map(|id| id.name.to_string()).collect(),
        Declaration::VariableDeclaration(constants) => constants
            .declarations
            .iter()
            .filter_map(|declarator| match &declarator.id {
                BindingPattern::BindingIdentifier(id) => Some(id.name.to_string()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

pub fn read(file: &ParsedFile, place: &dyn Fn(u32) -> (usize, usize), shapes: &mut Shapes) {
    Checked(&mut shapes.checked, false).visit_program(file.program);
    for statement in &file.program.body {
        imports(statement, shapes);
        shapes.module |= statement.as_module_declaration().is_some();
        let declaration = match statement {
            Statement::ExportDeclaration(export) => Some(&export.declaration),
            other => other.as_declaration(),
        };
        let Some(declaration) = declaration else { continue };
        shapes.locals.extend(locals(declaration));
        let mut declare = |name: &str, at: u32, written: Vec<Field>| {
            let (line, column) = place(at);
            shapes.types.push(Declared {
                name: name.to_string(),
                fields: written,
                line,
                column,
                exported: false,
            });
        };
        match declaration {
            Declaration::TSTypeAliasDeclaration(alias) if alias.type_parameters.is_none() => {
                let name = alias.id.name.as_str();
                match of(&alias.type_annotation) {
                    Some(Ty::Object(written)) => declare(name, alias.span.start, written),
                    Some(ty) => shapes.aliases.push((name.to_string(), ty)),
                    None => {}
                }
            }
            Declaration::TSInterfaceDeclaration(interface) => {
                let plain = interface.type_parameters.is_none() && interface.extends.is_empty();
                if let Some(written) = fields(&interface.body.body).filter(|_| plain) {
                    declare(interface.id.name.as_str(), interface.span.start, written);
                }
            }
            _ => {}
        }
    }
}
