//! What one file of the ambient graph can change in a program that does not import it.
use crate::typescript::typed::global_types::{declares_using, decoded, holds_source};
use crate::typescript::{ParsedFile, with_parsed};
use oxc_ast::ast::{
    ExportAllDeclaration, ExportDefaultDeclaration, ExportFromDeclaration, ExportNamedDeclaration, Expression,
};
use oxc_ast::ast::{
    ImportDeclaration, ImportExpression, Program, Statement, TSExportAssignment, TSImportEqualsDeclaration,
};
use oxc_ast::ast::{TSImportType, TSModuleReference, TSTypeName};
use oxc_ast_visit::{Visit, walk};
use regex::Regex;
use std::collections::HashMap;
use std::sync::LazyLock;

/// The compiler reads the names of a reference in any case, and also behind another comment on the line.
static REFERENCES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)///\s*<reference\s[^>]*?\b(lib|types|path)\s*=\s*["']([^"']+)["']"#).expect("pattern")
});

/// What the compiler imports by itself into a file with JSX, unless its options name another library.
const JSX_RUNTIME: &str = "react/jsx-runtime";

static REQUIRED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"\brequire\(\s*["']([^"']+)["']"#).expect("pattern"));

#[derive(Default, Debug, PartialEq)]
pub(super) struct Facts {
    /// The file declares global names, or nothing says that it does not.
    pub global: bool,
    /// The modules a module file augments.
    pub augments: Vec<String>,
    /// The modules a script declares.
    pub declares: Vec<String>,
    /// The libraries the file asks for.
    pub libs: Vec<String>,
    /// The type packages the file asks for by name, which the compiler looks up from the project's folder first.
    pub types: Vec<String>,
    /// The modules whose exports the file passes on under a name of its own: augmenting this module changes those too.
    pub passes: Vec<String>,
    /// The modules and files that this one loads, as it names them.
    pub loads: Vec<String>,
}

/// The modules a file names, and which of the names it imports it exports again, also from inside a namespace.
struct Passing<'p, 'a> {
    parsed: &'p ParsedFile<'a>,
    imported: HashMap<String, String>,
    exported: Vec<String>,
    passes: Vec<String>,
    loads: Vec<String>,
}

fn first_name(name: &TSTypeName) -> Option<String> {
    match name {
        TSTypeName::IdentifierReference(identifier) => Some(identifier.name.to_string()),
        TSTypeName::QualifiedName(name) => first_name(&name.left),
        TSTypeName::ThisExpression(_) => None,
    }
}

fn first_object(expression: &Expression) -> Option<String> {
    match expression {
        Expression::Identifier(identifier) => Some(identifier.name.to_string()),
        Expression::StaticMemberExpression(member) => first_object(&member.object),
        _ => None,
    }
}

impl<'a> Visit<'a> for Passing<'_, 'a> {
    fn visit_import_declaration(&mut self, it: &ImportDeclaration<'a>) {
        let source = self.parsed.halves.string(it.source.value);
        self.loads.push(source.clone());
        for specifier in it.specifiers.iter().flatten() {
            self.imported.insert(specifier.local().name.to_string(), source.clone());
        }
    }

    fn visit_ts_import_equals_declaration(&mut self, it: &TSImportEqualsDeclaration<'a>) {
        let named = match &it.module_reference {
            TSModuleReference::ExternalModuleReference(module) => {
                let source = self.parsed.halves.string(module.expression.value);
                self.loads.push(source.clone());
                self.imported.insert(it.id.name.to_string(), source);
                None
            }
            TSModuleReference::IdentifierReference(identifier) => Some(identifier.name.to_string()),
            TSModuleReference::QualifiedName(name) => first_name(&name.left),
        };
        self.exported.extend(named);
    }

    fn visit_export_from_declaration(&mut self, it: &ExportFromDeclaration<'a>) {
        self.passes.push(self.parsed.halves.string(it.source.value));
    }

    fn visit_export_all_declaration(&mut self, it: &ExportAllDeclaration<'a>) {
        self.passes.push(self.parsed.halves.string(it.source.value));
    }

    fn visit_export_named_declaration(&mut self, it: &ExportNamedDeclaration<'a>) {
        self.exported
            .extend(it.specifiers.iter().map(|specifier| specifier.local.name().to_string()));
    }

    fn visit_export_default_declaration(&mut self, it: &ExportDefaultDeclaration<'a>) {
        self.exported
            .extend(it.declaration.as_expression().and_then(first_object));
        walk::walk_export_default_declaration(self, it);
    }

    fn visit_ts_export_assignment(&mut self, it: &TSExportAssignment<'a>) {
        self.exported.extend(first_object(&it.expression));
    }

    fn visit_import_expression(&mut self, it: &ImportExpression<'a>) {
        if let Expression::StringLiteral(source) = &it.source {
            self.loads.push(self.parsed.halves.string(source.value));
        }
        walk::walk_import_expression(self, it);
    }

    fn visit_ts_import_type(&mut self, it: &TSImportType<'a>) {
        self.loads.push(self.parsed.halves.string(it.source.value));
        walk::walk_ts_import_type(self, it);
    }
}

fn read_modules(parsed: &ParsedFile, file: &str, text: &str, facts: &mut Facts) {
    let (imported, exported, passes, loads) =
        <(HashMap<String, String>, Vec<String>, Vec<String>, Vec<String>)>::default();
    let mut passing = Passing {
        parsed,
        imported,
        exported,
        passes,
        loads,
    };
    passing.visit_program(parsed.program);
    let Passing {
        imported,
        exported,
        mut passes,
        loads,
        ..
    } = passing;
    facts.loads.extend(loads.into_iter().chain(passes.iter().cloned()));
    if file.ends_with(".tsx") || file.ends_with(".jsx") {
        facts.loads.push(JSX_RUNTIME.to_string());
    }
    if is_script_language(file) {
        let required: Vec<String> = REQUIRED.captures_iter(text).map(|found| found[1].to_string()).collect();
        facts.loads.extend(required.iter().cloned());
        passes.extend(imported.into_values().chain(required));
    } else {
        passes.extend(exported.iter().filter_map(|name| imported.get(name)).cloned());
    }
    passes.sort();
    passes.dedup();
    facts.passes = passes;
}

fn is_module(program: &Program) -> bool {
    program.body.iter().any(|statement| match statement {
        Statement::TSImportEqualsDeclaration(import) => {
            matches!(import.module_reference, TSModuleReference::ExternalModuleReference(_))
        }
        Statement::TSNamespaceExportDeclaration(_) | Statement::TSExportAssignment(_) => true,
        other => other.is_module_declaration(),
    })
}

fn is_script_language(file: &str) -> bool {
    [".js", ".jsx", ".mjs", ".cjs"].iter().any(|end| file.ends_with(end))
}

fn read_program(parsed: &ParsedFile, facts: &mut Facts) {
    for statement in &parsed.program.body {
        match statement {
            Statement::TSGlobalDeclaration(_) | Statement::TSNamespaceExportDeclaration(_) => facts.global = true,
            Statement::TSExternalModuleDeclaration(module) => {
                facts.augments.push(parsed.halves.string(module.id.value));
            }
            _ => {}
        }
    }
}

fn of_text(file: &str, text: &str) -> Facts {
    let mut facts = Facts::default();
    for reference in REFERENCES.captures_iter(text) {
        let named = reference[2].to_string();
        match reference[1].to_lowercase().as_str() {
            "lib" => facts.libs.push(named.to_lowercase()),
            "types" => {
                facts.loads.push(named.clone());
                facts.types.push(named);
            }
            _ => facts.loads.push(format!("./{named}")),
        }
    }
    with_parsed(file, text, |parsed| {
        if parsed.panicked {
            facts.global = true;
            return;
        }
        read_program(parsed, &mut facts);
        read_modules(parsed, file, text, &mut facts);
        if !is_module(parsed.program) {
            facts.global = true;
            facts.declares = std::mem::take(&mut facts.augments);
        }
    });
    facts
}

/// A file that cannot be read counts as one that declares globals, and so does a source with a `using`, which makes
/// the compiler ask for global types.
pub(super) fn of(file: &str) -> Facts {
    let Ok(bytes) = std::fs::read(file) else {
        return Facts {
            global: true,
            ..Facts::default()
        };
    };
    let mut facts = of_text(file, &decoded(&bytes));
    facts.global = facts.global || (holds_source(file) && declares_using(file));
    facts
}

#[cfg(test)]
pub(super) fn of_test_text(file: &str, text: &str) -> Facts {
    of_text(file, text)
}
