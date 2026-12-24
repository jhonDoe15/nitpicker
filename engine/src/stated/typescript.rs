use super::facts::{Format, Listed, Stated, value_set};
use crate::typescript::ParsedFile;
use oxc_ast::ast::{
    Argument, ArrayExpressionElement, Expression, ImportOrExportKind, NewExpression, RegExpLiteral, TSEnumDeclaration,
    TSLiteral, TSType, TSTypeAliasDeclaration, VariableDeclaration, VariableDeclarator,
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
            Listed { name: name.to_string(), values, line, column }
        })
    }

    fn format(&mut self, pattern: &str, flags: &str, offset: u32) {
        let (line, column) = self.place(offset);
        self.stated.formats.push(Format { pattern: pattern.to_string(), flags: flags.to_string(), line, column });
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
        Expression::NewExpression(created) if named(&created.callee, "Set") => {
            created.arguments.first().and_then(Argument::as_expression).and_then(array_values)
        }
        Expression::CallExpression(call) if frozen(&call.callee) => {
            call.arguments.first().and_then(Argument::as_expression).and_then(array_values)
        }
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

    fn visit_new_expression(&mut self, created: &NewExpression<'a>) {
        if named(&created.callee, "RegExp") {
            let mut arguments = created.arguments.iter().map(|argument| argument.as_expression().and_then(text));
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
        let values = declarator.init.as_ref().filter(|_| self.constant).and_then(array_values);
        if let (Some(name), Some(values)) = (name, values) {
            let listed = self.listed(name.as_str(), values, declarator.span.start);
            self.stated.sources.extend(listed);
        }
        walk::walk_variable_declarator(self, declarator);
    }

    fn visit_ts_enum_declaration(&mut self, declared: &TSEnumDeclaration<'a>) {
        let values: Option<Vec<String>> =
            declared.body.members.iter().map(|member| member.initializer.as_ref().and_then(text)).collect();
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

pub fn read(path: &str, source: &str, stated: &mut Stated) -> Result<(), String> {
    crate::typescript::with_parsed(path, source, |file| {
        if file.panicked || !file.errors.is_empty() {
            return Err(file.errors.first().cloned().unwrap_or_else(|| "unparsed".to_string()));
        }
        stated.imports = specifiers(file);
        let lines = std::iter::once(0).chain(file.text.match_indices('\n').map(|(at, _)| at + 1)).collect();
        Reader { file, lines, constant: false, stated }.visit_program(file.program);
        Ok(())
    })
}
