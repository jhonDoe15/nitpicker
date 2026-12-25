use super::facts::{Format, Import, Listed, Stated, value_set};
use crate::typescript::ParsedFile;
use oxc_ast::ast::{
    Argument, ArrayExpressionElement, CallExpression, ExportAllDeclaration, ExportFromDeclaration, Expression,
    ImportDeclaration, ImportDeclarationSpecifier, ImportExpression, ImportOrExportKind, NewExpression, RegExpLiteral,
    TSEnumDeclaration, TSImportEqualsDeclaration, TSLiteral, TSModuleReference, TSType, TSTypeAliasDeclaration,
    VariableDeclaration, VariableDeclarator,
};
use oxc_ast_visit::{Visit, walk};

struct Reader<'f, 'a, 's> {
    file: &'f ParsedFile<'a>,
    lines: Vec<usize>,
    constant: bool,
    stated: &'s mut Stated,
}

impl Reader<'_, '_, '_> {
    fn place(&self, offset: u32) -> (usize, usize) {
        let offset = offset as usize;
        let line = self.lines.partition_point(|start| *start <= offset);
        let column = self.file.text[self.lines[line - 1]..offset].chars().count() + 1;
        (line, column)
    }

    fn listed(&self, name: &str, values: Vec<String>, offset: u32) -> Option<Listed> {
        value_set(values).map(|values| {
            let (line, column) = self.place(offset);
            Listed {
                name: name.to_string(),
                values,
                line,
                column,
            }
        })
    }

    fn library(&mut self, module: String, offset: u32) {
        let (line, column) = self.place(offset);
        self.stated.libraries.push(Import { module, line, column });
    }

    fn format(&mut self, pattern: &str, flags: &str, offset: u32) {
        let (line, column) = self.place(offset);
        self.stated.formats.push(Format {
            pattern: pattern.to_string(),
            flags: flags.to_string(),
            line,
            column,
        });
    }
}

fn text(expression: &Expression) -> Option<String> {
    match expression {
        Expression::StringLiteral(literal) => literal.value.as_str().map(String::from),
        _ => None,
    }
}

fn array_values(expression: &Expression) -> Option<Vec<String>> {
    match expression.without_parentheses() {
        Expression::ArrayExpression(array) => array
            .elements
            .iter()
            .map(|element| match element {
                ArrayExpressionElement::StringLiteral(literal) => literal.value.as_str().map(String::from),
                _ => None,
            })
            .collect(),
        Expression::TSAsExpression(wrapped) => array_values(&wrapped.expression),
        Expression::TSSatisfiesExpression(wrapped) => array_values(&wrapped.expression),
        Expression::NewExpression(created) if named(&created.callee, "Set") => created
            .arguments
            .first()
            .and_then(Argument::as_expression)
            .and_then(array_values),
        Expression::CallExpression(call) if frozen(&call.callee) => call
            .arguments
            .first()
            .and_then(Argument::as_expression)
            .and_then(array_values),
        _ => None,
    }
}

fn named(expression: &Expression, name: &str) -> bool {
    matches!(expression, Expression::Identifier(identifier) if identifier.name == name)
}

fn frozen(callee: &Expression) -> bool {
    matches!(callee, Expression::StaticMemberExpression(member)
        if member.property.name == "freeze" && named(&member.object, "Object"))
}

impl<'a> Visit<'a> for Reader<'_, 'a, '_> {
    fn visit_reg_exp_literal(&mut self, literal: &RegExpLiteral<'a>) {
        let flags = literal.regex.flags.to_inline_string();
        self.format(literal.regex.pattern.text.as_str(), flags.as_str(), literal.span.start);
    }

    fn visit_import_declaration(&mut self, import: &ImportDeclaration<'a>) {
        let only_types = import.specifiers.as_ref().is_some_and(|specifiers| {
            !specifiers.is_empty()
                && specifiers.iter().all(|specifier| {
                    matches!(specifier, ImportDeclarationSpecifier::ImportSpecifier(named)
                        if named.import_kind == ImportOrExportKind::Type)
                })
        });
        if import.import_kind == ImportOrExportKind::Value && !only_types {
            if let Some(module) = import.source.value.as_str() {
                self.library(module.to_string(), import.span.start);
            }
        }
    }

    fn visit_export_from_declaration(&mut self, export: &ExportFromDeclaration<'a>) {
        if export.export_kind == ImportOrExportKind::Value {
            if let Some(module) = export.source.value.as_str() {
                self.library(module.to_string(), export.span.start);
            }
        }
    }

    fn visit_export_all_declaration(&mut self, export: &ExportAllDeclaration<'a>) {
        if export.export_kind == ImportOrExportKind::Value {
            if let Some(module) = export.source.value.as_str() {
                self.library(module.to_string(), export.span.start);
            }
        }
    }

    fn visit_ts_import_equals_declaration(&mut self, import: &TSImportEqualsDeclaration<'a>) {
        if let TSModuleReference::ExternalModuleReference(external) = &import.module_reference {
            if let Some(module) = external.expression.value.as_str() {
                self.library(module.to_string(), import.span.start);
            }
        }
    }

    fn visit_import_expression(&mut self, import: &ImportExpression<'a>) {
        if let Some(module) = text(&import.source) {
            self.library(module, import.span.start);
        }
        walk::walk_import_expression(self, import);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if named(&call.callee, "require") {
            if let Some(module) = call.arguments.first().and_then(Argument::as_expression).and_then(text) {
                self.library(module, call.span.start);
            }
        }
        walk::walk_call_expression(self, call);
    }

    fn visit_new_expression(&mut self, created: &NewExpression<'a>) {
        if named(&created.callee, "RegExp") {
            let mut arguments = created
                .arguments
                .iter()
                .map(|argument| argument.as_expression().and_then(text));
            let pattern = arguments.next().flatten();
            let flags = arguments.next();
            if let (Some(pattern), false) = (pattern, matches!(flags, Some(None))) {
                self.format(&pattern, &flags.flatten().unwrap_or_default(), created.span.start);
            }
        }
        walk::walk_new_expression(self, created);
    }

    fn visit_variable_declaration(&mut self, declaration: &VariableDeclaration<'a>) {
        let outer = std::mem::replace(&mut self.constant, declaration.kind.is_const());
        walk::walk_variable_declaration(self, declaration);
        self.constant = outer;
    }

    fn visit_variable_declarator(&mut self, declarator: &VariableDeclarator<'a>) {
        let name = declarator.id.get_identifier_name();
        let values = declarator
            .init
            .as_ref()
            .filter(|_| self.constant)
            .and_then(array_values);
        if let (Some(name), Some(values)) = (name, values) {
            let listed = self.listed(name.as_str(), values, declarator.span.start);
            self.stated.sources.extend(listed);
        }
        walk::walk_variable_declarator(self, declarator);
    }

    fn visit_ts_enum_declaration(&mut self, declared: &TSEnumDeclaration<'a>) {
        let values: Option<Vec<String>> = declared
            .body
            .members
            .iter()
            .map(|member| member.initializer.as_ref().and_then(text))
            .collect();
        if let Some(values) = values {
            let listed = self.listed(declared.id.name.as_str(), values, declared.span.start);
            self.stated.sources.extend(listed);
        }
    }

    fn visit_ts_type_alias_declaration(&mut self, alias: &TSTypeAliasDeclaration<'a>) {
        if let TSType::TSUnionType(union) = &alias.type_annotation {
            let values: Option<Vec<String>> = union
                .types
                .iter()
                .map(|member| match member {
                    TSType::TSLiteralType(literal) => match &literal.literal {
                        TSLiteral::StringLiteral(value) => value.value.as_str().map(String::from),
                        _ => None,
                    },
                    _ => None,
                })
                .collect();
            if let Some(values) = values {
                let listed = self.listed(alias.id.name.as_str(), values, alias.span.start);
                self.stated.restatements.extend(listed);
            }
        }
    }
}

fn specifiers(file: &ParsedFile) -> Vec<String> {
    use oxc_ast::ast::Statement;
    file.program
        .body
        .iter()
        .filter_map(|statement| match statement {
            Statement::ImportDeclaration(import) => import.source.value.as_str().map(String::from),
            Statement::ExportFromDeclaration(export) if export.export_kind == ImportOrExportKind::Value => {
                export.source.value.as_str().map(String::from)
            }
            Statement::ExportAllDeclaration(export) => export.source.value.as_str().map(String::from),
            _ => None,
        })
        .collect()
}

pub fn read(path: &str, source: &str, listing: bool, stated: &mut Stated) -> Result<(), String> {
    crate::typescript::with_tokens(path, source, |file| {
        if file.panicked || !file.errors.is_empty() {
            return Err(file.errors.first().cloned().unwrap_or_else(|| "unparsed".to_string()));
        }
        stated.imports = specifiers(file);
        if listing {
            stated.written = super::blocks::script(file);
        }
        let lines: Vec<usize> = std::iter::once(0)
            .chain(file.text.match_indices('\n').map(|(at, _)| at + 1))
            .collect();
        let mut reader = Reader {
            file,
            lines,
            constant: false,
            stated,
        };
        reader.visit_program(file.program);
        let mut shapes = std::mem::take(&mut reader.stated.shapes);
        super::shapes::read(file, &|at| reader.place(at), &mut shapes);
        reader.stated.shapes = shapes;
        let mut blocks = Vec::new();
        super::hooks::read(path, source, &|at| reader.place(at), &mut blocks);
        reader.stated.blocks = blocks;
        let mut copies = Vec::new();
        super::provided::read(path, source, &|at| reader.place(at), &mut copies);
        reader.stated.copies = copies;
        Ok(())
    })
}
