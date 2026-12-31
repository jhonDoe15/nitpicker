//! The `[module, dynamic]` pairs dependency-cruiser finds again when it reads a file as JavaScript after the
//! transpile: a TypeScript dependency without such a pair is pre-compilation only. The compiler leaves out type-only
//! imports and re-exports, imports whose bindings no value uses, `import x = require()` and `export =` (which it does
//! not emit for ECMAScript modules) and everything in an ambient (`declare`) context. With `verbatimModuleSyntax` it
//! leaves out only what is written as type-only; when it writes CommonJS it keeps `import x = require()` whose binding
//! a value uses and `export =`; the automatic JSX transform adds its own runtime imports.
use super::extract::{first_argument, literal_text};
use super::factories::{Factories, JsxImports};
use super::transpile::{Transpile, late_class_start, metadata_uses, refusal};
use crate::typescript::ParsedFile;
use oxc_ast::ast::{ArrayExpressionElement, CallExpression, Class, Expression, ExpressionStatement, Function};
use oxc_ast::ast::{Declaration, TSImportEqualsDeclaration, TSModuleReference};
use oxc_ast::ast::{ImportExpression, PropertyDefinition, Statement, TSEnumDeclaration, TSExportAssignment};
use oxc_ast::ast::{TSExternalModuleDeclaration, TSGlobalDeclaration, TSNamespaceDeclaration, VariableDeclaration};
use oxc_ast_visit::{Visit, walk};
use oxc_span::GetSpan;
use oxc_syntax::scope::ScopeFlags;

pub(super) type Kept = Vec<(String, bool)>;

const CARRY: &str = "a module name the engine cannot carry";

/// A JavaScript source, read as it is: every import, re-export, `import()`, `require()` and AMD dependency list.
pub(super) fn read_as_is(parsed: &ParsedFile) -> Result<Kept, String> {
    let mut calls = Calls {
        kept: Vec::new(),
        failed: false,
        cjs: false,
        latest: 0,
    };
    for statement in &parsed.program.body {
        if let Some(module) = declared_source(statement) {
            push_named(&mut calls.kept, module)?;
        }
    }
    calls.visit_program(parsed.program);
    if calls.failed {
        Err(CARRY.to_string())
    } else {
        Ok(calls.kept)
    }
}

/// A TypeScript source after the compiler's transpile, set up as `transpile` says.
pub(super) fn transpiled(parsed: &ParsedFile, transpile: &Transpile, path: &str) -> Result<Kept, String> {
    if has_factory_pragma(parsed) {
        return Err("a JSX factory pragma".to_string());
    }
    let built = oxc_semantic::SemanticBuilder::new().build(parsed.program);
    if let Some(error) = built.diagnostics.first() {
        return Err(format!("a scope error the compiler emits around: {error}"));
    }
    let semantic = built.semantic;
    if let Some(reason) = refusal(parsed, &semantic, transpile) {
        return Err(reason.to_string());
    }
    let mut factories = Factories::of(&semantic, parsed);
    if transpile.metadata && !transpile.verbatim {
        let Some(named) = metadata_uses(parsed, &semantic, transpile.loose_nulls) else {
            return Err("decorator metadata that depends on strictNullChecks, which is not set".to_string());
        };
        factories.keep(named);
    }
    if let Some(reason) = factories.jsx_refusal().filter(|_| !transpile.verbatim) {
        return Err(reason.to_string());
    }
    let mut calls = Calls {
        kept: Vec::new(),
        failed: false,
        cjs: transpile.cjs,
        latest: 0,
    };
    for statement in &parsed.program.body {
        let before = calls.kept.len();
        let emitted = match statement {
            Statement::ImportDeclaration(import) if transpile.verbatim => !import.import_kind.is_type(),
            Statement::ImportDeclaration(import) => factories.emits(import),
            Statement::ExportAllDeclaration(export) => !export.export_kind.is_type(),
            Statement::ExportFromDeclaration(export) => {
                let named = export
                    .specifiers
                    .iter()
                    .any(|specifier| !specifier.export_kind.is_type());
                !export.export_kind.is_type() && (transpile.verbatim || named)
            }
            _ => false,
        };
        if let Some(module) = declared_source(statement).filter(|_| emitted) {
            push_named(&mut calls.kept, module)?;
        }
        if let Some(module) = required(statement, transpile, &factories) {
            push_named(&mut calls.kept, module)?;
        }
        if calls.kept.len() > before {
            calls.latest = calls.latest.max(statement.span().start);
        }
    }
    calls.visit_program(parsed.program);
    let late = late_class_start(parsed.program, transpile.decorators).filter(|_| transpile.keeps_fields(path));
    if late.is_some_and(|start| start <= calls.latest) {
        return Err("a dependency after class syntax the JavaScript reader cannot parse".to_string());
    }
    if let Some((runtime, source)) = &transpile.automatic {
        let jsx = JsxImports::of(parsed.program);
        let added = [(runtime, jsx.runtime), (source, jsx.source)]
            .into_iter()
            .filter(|(_, used)| *used);
        calls.kept.extend(added.map(|(module, _)| (module.clone(), false)));
    }
    if calls.failed {
        Err(CARRY.to_string())
    } else {
        Ok(calls.kept)
    }
}

/// The module of an `import x = require()` the compiler writes as a `require()` call: only for CommonJS, always when
/// exported or under `verbatimModuleSyntax`, otherwise when a value uses `x`; never when it is type-only.
fn required<'a>(statement: &'a Statement<'a>, transpile: &Transpile, factories: &Factories) -> Option<Option<&'a str>> {
    let (equals, exported) = match statement {
        Statement::TSImportEqualsDeclaration(equals) => (equals, false),
        Statement::ExportDeclaration(export) => match &export.declaration {
            Declaration::TSImportEqualsDeclaration(equals) => (equals, true),
            _ => return None,
        },
        _ => return None,
    };
    let TSModuleReference::ExternalModuleReference(reference) = &equals.module_reference else {
        return None;
    };
    let written = transpile.cjs
        && !equals.import_kind.is_type()
        && (exported || transpile.verbatim || binding_used(equals, factories));
    written.then_some(reference.expression.value.as_str())
}

fn binding_used(equals: &TSImportEqualsDeclaration, factories: &Factories) -> bool {
    equals.id.symbol_id.get().is_some_and(|symbol| factories.uses(symbol))
}

fn declared_source<'a>(statement: &'a Statement<'a>) -> Option<Option<&'a str>> {
    match statement {
        Statement::ImportDeclaration(import) => Some(import.source.value.as_str()),
        Statement::ExportAllDeclaration(export) => Some(export.source.value.as_str()),
        Statement::ExportFromDeclaration(export) => Some(export.source.value.as_str()),
        _ => None,
    }
}

fn push_named(kept: &mut Kept, module: Option<&str>) -> Result<(), String> {
    let module = module.ok_or_else(|| CARRY.to_string())?;
    if !module.is_empty() {
        kept.push((module.to_string(), false));
    }
    Ok(())
}

fn has_factory_pragma(parsed: &ParsedFile) -> bool {
    parsed.program.comments.iter().any(|comment| {
        let text = parsed.slice(comment.span.start, comment.span.end);
        text.contains("@jsx")
    })
}

/// `require()`, `import()` and AMD dependency lists outside ambient declarations, and outside `export =` unless the
/// compiler writes CommonJS: it drops `export =` for ECMAScript modules.
struct Calls {
    kept: Kept,
    failed: bool,
    cjs: bool,
    latest: u32,
}

impl Calls {
    fn push(&mut self, module: Option<Option<&str>>, dynamic: bool, at: u32) {
        match module {
            Some(Some(module)) if dynamic || !module.is_empty() => {
                self.kept.push((module.to_string(), dynamic));
                self.latest = self.latest.max(at);
            }
            Some(None) => self.failed = true,
            _ => {}
        }
    }

    fn unless_ambient(&mut self, declare: bool, walk: impl FnOnce(&mut Self)) {
        if !declare {
            walk(self);
        }
    }
}

fn is_amd(callee: &Expression) -> bool {
    matches!(callee, Expression::Identifier(name) if name.name == "define" || name.name == "require")
}

impl<'a> Visit<'a> for Calls {
    fn visit_expression_statement(&mut self, it: &ExpressionStatement<'a>) {
        if let Expression::CallExpression(call) = &it.expression
            && is_amd(&call.callee)
        {
            for argument in &call.arguments {
                let Some(Expression::ArrayExpression(list)) = argument.as_expression() else {
                    continue;
                };
                for element in &list.elements {
                    if let ArrayExpressionElement::StringLiteral(literal) = element {
                        self.push(Some(literal.value.as_str()), false, literal.span.start);
                    }
                }
            }
        }
        walk::walk_expression_statement(self, it);
    }

    fn visit_call_expression(&mut self, it: &CallExpression<'a>) {
        if matches!(it.callee.without_parentheses(), Expression::Identifier(callee) if callee.name == "require") {
            self.push(
                literal_text(first_argument(it).map(Expression::without_parentheses)),
                false,
                it.span.start,
            );
        }
        walk::walk_call_expression(self, it);
    }

    fn visit_import_expression(&mut self, it: &ImportExpression<'a>) {
        self.push(literal_text(Some(it.source.without_parentheses())), true, it.span.start);
        walk::walk_import_expression(self, it);
    }

    fn visit_variable_declaration(&mut self, it: &VariableDeclaration<'a>) {
        self.unless_ambient(it.declare, |this| walk::walk_variable_declaration(this, it));
    }

    fn visit_function(&mut self, it: &Function<'a>, flags: ScopeFlags) {
        self.unless_ambient(it.declare, |this| walk::walk_function(this, it, flags));
    }

    fn visit_class(&mut self, it: &Class<'a>) {
        self.unless_ambient(it.declare, |this| walk::walk_class(this, it));
    }

    fn visit_property_definition(&mut self, it: &PropertyDefinition<'a>) {
        self.unless_ambient(it.declare, |this| walk::walk_property_definition(this, it));
    }

    fn visit_ts_namespace_declaration(&mut self, it: &TSNamespaceDeclaration<'a>) {
        self.unless_ambient(it.declare, |this| walk::walk_ts_namespace_declaration(this, it));
    }

    fn visit_ts_enum_declaration(&mut self, it: &TSEnumDeclaration<'a>) {
        self.unless_ambient(it.declare, |this| walk::walk_ts_enum_declaration(this, it));
    }

    fn visit_ts_export_assignment(&mut self, it: &TSExportAssignment<'a>) {
        if self.cjs {
            walk::walk_ts_export_assignment(self, it);
        }
    }

    fn visit_ts_external_module_declaration(&mut self, _: &TSExternalModuleDeclaration<'a>) {}

    fn visit_ts_global_declaration(&mut self, _: &TSGlobalDeclaration<'a>) {}
}
