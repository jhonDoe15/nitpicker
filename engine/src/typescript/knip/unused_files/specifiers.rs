//! `extractSpecifiers` of `typescript/follow-imports.ts`: every module that a file outside the project names.
use super::calls_of_files::required_file;
use crate::typescript::knip::unused_exports::named_in_comments;
use crate::typescript::resolve::{recorded, with_named_parsed};
use oxc_ast::ast::{
    Argument, CallExpression, ExportAllDeclaration, ExportFromDeclaration, Expression, ImportDeclaration,
    ImportExpression, StringLiteral, TSImportEqualsDeclaration, TSModuleBlock, TSModuleReference, TemplateLiteral,
};
use oxc_ast_visit::{Visit, walk};
use oxc_span::{GetSpan, Span};
use std::path::Path;

struct Specifiers<'s> {
    text: &'s str,
    /// How many `declare module` blocks are open: the parser lists no import of theirs.
    modules: usize,
    found: Vec<(Part, String)>,
}

/// The parts of a file in the order knip lists their names.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Part {
    Import,
    Export,
    Dynamic,
    Require,
}

/// The names, or `None` for a file that cannot be read.
pub(super) fn specifiers(file: &Path) -> Option<Vec<String>> {
    let text = crate::engine::encoding::read_typescript(file).ok()?;
    with_named_parsed(&file.to_string_lossy(), &text, |parsed| {
        let mut specifiers = Specifiers {
            text: parsed.text,
            modules: 0,
            found: Vec::new(),
        };
        specifiers.visit_program(parsed.program);
        if let Some(recorded) = recorded(parsed) {
            with_named_parsed(parsed.path, &recorded.statements, |kept| {
                specifiers.visit_program(kept.program);
            });
            for span in recorded.dynamic {
                specifiers.dynamic(span);
            }
        }
        specifiers.found.sort_by_key(|(part, _)| *part);
        let mut found: Vec<String> = specifiers.found.into_iter().map(|(_, name)| name).collect();
        found.extend(named_in_comments(parsed.program, parsed.text));
        found
    })
}

fn whole(template: &TemplateLiteral) -> Option<String> {
    let ([only], []) = (template.quasis.as_slice(), template.expressions.as_slice()) else {
        return None;
    };
    only.value.cooked.and_then(oxc_str::JSStr::as_str).map(String::from)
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

impl Specifiers<'_> {
    fn add(&mut self, part: Part, module: &StringLiteral) {
        let name = module.value.as_str().filter(|_| self.modules == 0);
        self.found.extend(name.map(|name| (part, name.to_string())));
    }

    /// The text between the brackets of `import()`, whatever it is, unless it looks put together.
    fn dynamic(&mut self, span: Span) {
        let written = without_quotes(&self.text[span.start as usize..span.end as usize]);
        if !written.is_empty() && !written.contains(['$', '+']) {
            self.found.push((Part::Dynamic, written.to_string()));
        }
    }

    fn required(&mut self, name: Option<String>) {
        self.found.extend(name.map(|name| (Part::Require, name)));
    }
}

impl<'a> Visit<'a> for Specifiers<'_> {
    fn visit_ts_module_block(&mut self, it: &TSModuleBlock<'a>) {
        self.modules += 1;
        walk::walk_ts_module_block(self, it);
        self.modules -= 1;
    }

    fn visit_import_declaration(&mut self, it: &ImportDeclaration<'a>) {
        self.add(Part::Import, &it.source);
        walk::walk_import_declaration(self, it);
    }

    fn visit_export_from_declaration(&mut self, it: &ExportFromDeclaration<'a>) {
        self.add(Part::Export, &it.source);
        walk::walk_export_from_declaration(self, it);
    }

    fn visit_export_all_declaration(&mut self, it: &ExportAllDeclaration<'a>) {
        self.add(Part::Export, &it.source);
        walk::walk_export_all_declaration(self, it);
    }

    fn visit_ts_import_equals_declaration(&mut self, it: &TSImportEqualsDeclaration<'a>) {
        if let TSModuleReference::ExternalModuleReference(reference) = &it.module_reference {
            self.required(reference.expression.value.as_str().map(String::from));
        }
        walk::walk_ts_import_equals_declaration(self, it);
    }

    fn visit_import_expression(&mut self, it: &ImportExpression<'a>) {
        self.dynamic(it.source.span());
        walk::walk_import_expression(self, it);
    }

    fn visit_call_expression(&mut self, it: &CallExpression<'a>) {
        if matches!(&it.callee, Expression::Identifier(callee) if callee.name == "require") {
            self.required(match it.arguments.first() {
                Some(Argument::StringLiteral(literal)) => literal.value.as_str().map(String::from),
                Some(Argument::TemplateLiteral(template)) => whole(template),
                _ => None,
            });
        }
        self.required(required_file(it).map(|named| named.specifier));
        walk::walk_call_expression(self, it);
    }
}
