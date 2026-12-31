//! The modules a file names, and whether each name is there when the file runs.
mod written;

use crate::typescript::EXTENSIONS;
use crate::typescript::ParsedFile;
use crate::typescript::resolve::with_side_parsed;
use oxc_ast::ast::{
    Argument, CallExpression, ExportAllDeclaration, ExportFromDeclaration, Expression, ImportDeclaration,
    ImportDeclarationSpecifier, ImportExpression, TSImportEqualsDeclaration, TSModuleReference, TemplateLiteral,
};
use oxc_ast_visit::{Visit, walk};
use oxc_str::JSStr;
use regex::Regex;
use std::path::Path;
use std::sync::LazyLock;
use written::written;

#[derive(Clone, Debug, PartialEq)]
pub struct Reference {
    pub specifier: String,
    /// Whether the name loads the module, not only its types.
    pub runtime: bool,
    /// Whether it is the lone string in the brackets of an `import()`.
    pub dynamic: bool,
}

#[derive(Default)]
struct Named(Vec<Reference>);

fn whole_text<'a>(template: &TemplateLiteral<'a>) -> Option<&'a str> {
    match (template.quasis.as_slice(), template.expressions.as_slice()) {
        ([only], []) => only.value.cooked.and_then(JSStr::as_str),
        _ => None,
    }
}

/// `import {} from` runs the module, unlike `export {} from`.
fn imports_at_runtime(import: &ImportDeclaration) -> bool {
    if import.import_kind.is_type() {
        return false;
    }
    let Some(specifiers) = &import.specifiers else {
        return true;
    };
    let is_value = |specifier: &ImportDeclarationSpecifier| match specifier {
        ImportDeclarationSpecifier::ImportSpecifier(named) => !named.import_kind.is_type(),
        _ => true,
    };
    specifiers.is_empty() || specifiers.iter().any(is_value)
}

impl Named {
    fn add(&mut self, specifier: Option<&str>, runtime: bool) {
        self.0.extend(specifier.map(|specifier| Reference {
            specifier: specifier.to_string(),
            runtime,
            dynamic: false,
        }));
    }
}

impl<'a> Visit<'a> for Named {
    fn visit_import_declaration(&mut self, it: &ImportDeclaration<'a>) {
        self.add(it.source.value.as_str(), imports_at_runtime(it));
        walk::walk_import_declaration(self, it);
    }

    fn visit_export_from_declaration(&mut self, it: &ExportFromDeclaration<'a>) {
        let has_value = it.specifiers.iter().any(|named| !named.export_kind.is_type());
        self.add(it.source.value.as_str(), !it.export_kind.is_type() && has_value);
        walk::walk_export_from_declaration(self, it);
    }

    fn visit_export_all_declaration(&mut self, it: &ExportAllDeclaration<'a>) {
        self.add(it.source.value.as_str(), !it.export_kind.is_type());
        walk::walk_export_all_declaration(self, it);
    }

    fn visit_ts_import_equals_declaration(&mut self, it: &TSImportEqualsDeclaration<'a>) {
        if let TSModuleReference::ExternalModuleReference(reference) = &it.module_reference {
            self.add(reference.expression.value.as_str(), !it.import_kind.is_type());
        }
        walk::walk_ts_import_equals_declaration(self, it);
    }

    fn visit_import_expression(&mut self, it: &ImportExpression<'a>) {
        match &it.source {
            Expression::StringLiteral(literal) => self.0.extend(literal.value.as_str().map(|specifier| Reference {
                specifier: specifier.to_string(),
                runtime: true,
                dynamic: it.options.is_none(),
            })),
            Expression::TemplateLiteral(template) => self.add(whole_text(template), true),
            _ => {}
        }
        walk::walk_import_expression(self, it);
    }

    fn visit_call_expression(&mut self, it: &CallExpression<'a>) {
        if matches!(&it.callee, Expression::Identifier(callee) if callee.name == "require") {
            match it.arguments.first() {
                Some(Argument::StringLiteral(literal)) => self.add(literal.value.as_str(), true),
                Some(Argument::TemplateLiteral(template)) => self.add(whole_text(template), true),
                _ => {}
            }
        }
        walk::walk_call_expression(self, it);
    }
}

static SCRIPT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?is)<script\b[^>]*>(.*?)</script>").expect("a script of a component"));

fn is_script(path: &str) -> bool {
    let extension = Path::new(path).extension().and_then(|extension| extension.to_str());
    extension.is_some_and(|extension| EXTENSIONS.contains(&extension))
}

/// A script with a syntax error is read by its tokens, as nothing of it may be left in the tree.
fn of_script(path: &str, text: &str) -> Vec<Reference> {
    let named = |parsed: &ParsedFile| {
        let mut named = Named::default();
        named.visit_program(parsed.program);
        named.0
    };
    with_side_parsed(path, text, named).unwrap_or_else(|| written(text))
}

/// Every module the file names, in source order: imports, re-exports, `require` and `import()`. A component, such as a
/// Vue file, names those of its scripts. Any other file that is no script is read by its tokens.
pub fn references(path: &str, text: &str) -> Vec<Reference> {
    if is_script(path) {
        return of_script(path, text);
    }
    let mut scripts = SCRIPT.captures_iter(text).peekable();
    if scripts.peek().is_none() {
        return written(text);
    }
    let as_script = format!("{path}.ts");
    scripts.flat_map(|script| of_script(&as_script, &script[1])).collect()
}
