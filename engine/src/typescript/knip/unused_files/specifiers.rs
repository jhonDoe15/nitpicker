//! `extractSpecifiers` of `typescript/follow-imports.ts`: every module that a file outside the project names.
use super::calls_of_files::is_call_of_file;
use crate::typescript::knip::unused_exports::comments_import;
use crate::typescript::resolve::with_named_parsed;
use oxc_ast::ast::{
    Argument, CallExpression, ExportAllDeclaration, ExportFromDeclaration, Expression, ImportDeclaration,
    ImportExpression, TSImportEqualsDeclaration, TSModuleReference, TemplateLiteral,
};
use oxc_ast_visit::{Visit, walk};
use oxc_span::GetSpan;
use std::path::Path;

struct Specifiers<'s> {
    text: &'s str,
    found: Vec<String>,
    is_settled: bool,
}

/// The names, or `None` for a file that knip may read otherwise: one that does not parse cleanly, names a module in
/// a comment or a `require.resolve` call, or declares one.
pub(super) fn specifiers(file: &Path) -> Option<Vec<String>> {
    let text = crate::engine::encoding::read_typescript(file).ok()?;
    if text.contains("declare") {
        return None;
    }
    let parsed = with_named_parsed(&file.to_string_lossy(), &text, |parsed| {
        let mut specifiers = Specifiers {
            text: parsed.text,
            found: Vec::new(),
            is_settled: true,
        };
        specifiers.visit_program(parsed.program);
        (specifiers.is_settled && !comments_import(parsed.program, parsed.text)).then_some(specifiers.found)
    });
    parsed.flatten()
}

fn whole(template: &TemplateLiteral) -> Option<String> {
    let ([only], []) = (template.quasis.as_slice(), template.expressions.as_slice()) else {
        return None;
    };
    only.value.cooked.and_then(|cooked| cooked.as_str()).map(String::from)
}

/// `stripQuotes`.
fn without_quotes(text: &str) -> &str {
    let quote = |quote: &char| text.len() >= 2 && text.starts_with(*quote) && text.ends_with(*quote);
    if ['"', '\'', '`'].iter().any(quote) {
        &text[1..text.len() - 1]
    } else {
        text
    }
}

impl<'a> Visit<'a> for Specifiers<'_> {
    fn visit_import_declaration(&mut self, it: &ImportDeclaration<'a>) {
        self.found.extend(it.source.value.as_str().map(String::from));
        walk::walk_import_declaration(self, it);
    }

    fn visit_export_from_declaration(&mut self, it: &ExportFromDeclaration<'a>) {
        self.found.extend(it.source.value.as_str().map(String::from));
        walk::walk_export_from_declaration(self, it);
    }

    fn visit_export_all_declaration(&mut self, it: &ExportAllDeclaration<'a>) {
        self.found.extend(it.source.value.as_str().map(String::from));
        walk::walk_export_all_declaration(self, it);
    }

    fn visit_ts_import_equals_declaration(&mut self, it: &TSImportEqualsDeclaration<'a>) {
        if let TSModuleReference::ExternalModuleReference(reference) = &it.module_reference {
            self.found.extend(reference.expression.value.as_str().map(String::from));
        }
        walk::walk_ts_import_equals_declaration(self, it);
    }

    /// The text between the brackets, whatever it is, unless it looks put together.
    fn visit_import_expression(&mut self, it: &ImportExpression<'a>) {
        let span = it.source.span();
        let written = without_quotes(&self.text[span.start as usize..span.end as usize]);
        if !written.is_empty() && !written.contains(['$', '+']) {
            self.found.push(written.to_string());
        }
        walk::walk_import_expression(self, it);
    }

    fn visit_call_expression(&mut self, it: &CallExpression<'a>) {
        if matches!(&it.callee, Expression::Identifier(callee) if callee.name == "require") {
            self.found.extend(match it.arguments.first() {
                Some(Argument::StringLiteral(literal)) => literal.value.as_str().map(String::from),
                Some(Argument::TemplateLiteral(template)) => whole(template),
                _ => None,
            });
        }
        self.is_settled &= !is_call_of_file(it);
        walk::walk_call_expression(self, it);
    }
}
