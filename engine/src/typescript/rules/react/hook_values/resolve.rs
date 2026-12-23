//! The function a name stands for, followed through imports and re-exports of project files, and whether what it
//! returns is new on every call.
use super::freshness::{Body, Kind, Want, arrow_body, function_body};
use super::{is_hook_name, returns};
use crate::typescript::ParsedFile;
use crate::typescript::resolve::{Modules, note_unread, with_side_parsed};
use oxc_ast::ast::{
    Declaration, ExportDefaultDeclarationKind, Expression, ImportDeclarationSpecifier, ModuleExportName,
    ObjectExpression, ObjectPropertyKind, Program, PropertyKind, Statement,
};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{LazyLock, Mutex};

const MAX_DEPTH: usize = 8;

type Asked = (String, String, Want);

static EXPORTS: LazyLock<Mutex<HashMap<Asked, Option<Kind>>>> = LazyLock::new(Default::default);

#[derive(Clone, Copy)]
struct Module<'b, 'a> {
    path: &'b str,
    program: &'b Program<'a>,
}

fn export_name<'b>(name: &'b ModuleExportName) -> Option<&'b str> {
    match name {
        ModuleExportName::StringLiteral(literal) => literal.value.as_str(),
        ModuleExportName::IdentifierName(identifier) => Some(identifier.name.as_str()),
        ModuleExportName::IdentifierReference(identifier) => Some(identifier.name.as_str()),
    }
}

/// The body of the function a module declares under `name` at its top level.
fn declared<'b, 'a>(module: Module<'b, 'a>, name: &str) -> Option<Option<Body<'b, 'a>>> {
    module.program.body.iter().find_map(|statement| {
        let declaration = match statement {
            Statement::ExportDeclaration(export) => Some(&export.declaration),
            other => other.as_declaration(),
        };
        match declaration {
            Some(Declaration::FunctionDeclaration(function)) => {
                let named = function.id.as_ref().is_some_and(|id| id.name == name);
                named.then(|| function_body(function))
            }
            Some(Declaration::VariableDeclaration(variables)) => variables.declarations.iter().find_map(|each| {
                let named = each.id.get_binding_identifier().is_some_and(|id| id.name == name);
                let init = each.init.as_ref().filter(|_| named && variables.kind.is_const())?;
                Some(match init.without_parentheses() {
                    Expression::ArrowFunctionExpression(arrow) => arrow_body(arrow),
                    Expression::FunctionExpression(function) => function_body(function),
                    _ => None,
                })
            }),
            _ => None,
        }
    })
}

fn imported<'b>(module: Module<'b, '_>, name: &str) -> Option<(&'b str, &'b str)> {
    module.program.body.iter().find_map(|statement| {
        let Statement::ImportDeclaration(import) = statement else { return None };
        let source = import.source.value.as_str()?;
        import.specifiers.iter().flatten().find_map(|specifier| match specifier {
            ImportDeclarationSpecifier::ImportSpecifier(each) if each.local.name == name => {
                Some((source, export_name(&each.imported)?))
            }
            ImportDeclarationSpecifier::ImportDefaultSpecifier(each) if each.local.name == name => {
                Some((source, "default"))
            }
            _ => None,
        })
    })
}

/// Whether what a call of the module-level `name` returns is new on each call.
fn named(module: Module, name: &str, want: &Want, depth: usize) -> Option<Kind> {
    if depth > MAX_DEPTH {
        return None;
    }
    if let Some(body) = declared(module, name) {
        return returned(module, body?, want, depth + 1);
    }
    let (source, exported) = imported(module, name)?;
    from_file(module, source, exported, want, depth + 1)
}

fn from_file(module: Module, source: &str, name: &str, want: &Want, depth: usize) -> Option<Kind> {
    let file = Modules::shared().project_file(source, Path::new(module.path))?;
    let path = file.to_string_lossy().into_owned();
    let asked = (path.clone(), name.to_string(), want.clone());
    if let Some(known) = EXPORTS.lock().expect("lock").get(&asked) {
        return *known;
    }
    let Ok(text) = std::fs::read_to_string(&file) else {
        note_unread(&file);
        return None;
    };
    let read = |parsed: &ParsedFile| exported(Module { path: &path, program: parsed.program }, name, want, depth);
    let found = with_side_parsed(&path, &text, read).unwrap_or_else(|| {
        note_unread(&file);
        None
    });
    EXPORTS.lock().expect("lock").insert(asked, found);
    found
}

fn default_export(module: Module, want: &Want, depth: usize) -> Option<Kind> {
    let declaration = module.program.body.iter().find_map(|statement| match statement {
        Statement::ExportDefaultDeclaration(export) => Some(&export.declaration),
        _ => None,
    })?;
    match declaration {
        ExportDefaultDeclarationKind::FunctionDeclaration(function) => {
            returned(module, function_body(function)?, want, depth)
        }
        other => match other.as_expression()?.without_parentheses() {
            Expression::ArrowFunctionExpression(arrow) => returned(module, arrow_body(arrow)?, want, depth),
            Expression::Identifier(identifier) => named(module, identifier.name.as_str(), want, depth),
            _ => None,
        },
    }
}

fn exported(module: Module, name: &str, want: &Want, depth: usize) -> Option<Kind> {
    if depth > MAX_DEPTH {
        return None;
    }
    if name == "default" {
        if let Some(found) = default_export(module, want, depth) {
            return Some(found);
        }
    }
    for statement in &module.program.body {
        match statement {
            Statement::ExportDeclaration(_) => {}
            Statement::ExportNamedDeclaration(export) => {
                let found = export.specifiers.iter().find(|each| export_name(&each.exported) == Some(name));
                if let Some(found) = found {
                    return named(module, export_name(&found.local)?, want, depth + 1);
                }
            }
            Statement::ExportFromDeclaration(export) => {
                let found = export.specifiers.iter().find(|each| export_name(&each.exported) == Some(name));
                if let Some(found) = found {
                    let source = export.source.value.as_str()?;
                    return from_file(module, source, export_name(&found.local)?, want, depth + 1);
                }
            }
            _ => {}
        }
    }
    if let Some(body) = declared(module, name) {
        return returned(module, body?, want, depth + 1);
    }
    module.program.body.iter().find_map(|statement| {
        let Statement::ExportAllDeclaration(export) = statement else { return None };
        let source = export.source.value.as_str().filter(|_| export.exported.is_none())?;
        from_file(module, source, name, want, depth + 1)
    })
}

struct Scope<'s, 'b, 'a> {
    module: Module<'b, 'a>,
    constants: &'s returns::Collected<'b, 'a>,
}

fn returned(module: Module, body: Body, want: &Want, depth: usize) -> Option<Kind> {
    match body {
        Body::Expression(expression) => {
            let empty = returns::Collected::default();
            value(&Scope { module, constants: &empty }, expression, want, depth)
        }
        Body::Block(block) => {
            let found = returns::of(&block.statements)?;
            let scope = Scope { module, constants: &found };
            let mut kinds = found.returns.iter().map(|each| value(&scope, (*each)?, want, depth));
            let first = kinds.next()??;
            kinds.all(|kind| kind.is_some()).then_some(first)
        }
    }
}

fn property(scope: &Scope, object: &ObjectExpression, key: &str, depth: usize) -> Option<Kind> {
    for each in object.properties.iter().rev() {
        let ObjectPropertyKind::ObjectProperty(found) = each else { return None };
        if found.computed {
            return None;
        }
        if found.key.static_name().is_some_and(|name| name == key) {
            let kept = found.kind == PropertyKind::Init;
            return kept.then(|| value(scope, &found.value, &Want::Whole, depth + 1)).flatten();
        }
    }
    None
}

/// The `const` of this name in the function, when there is just one.
fn constant<'b, 'a>(scope: &Scope<'_, 'b, 'a>, name: &str) -> Option<&'b Expression<'a>> {
    let mut found = scope.constants.constants.iter().filter(|each| {
        each.id.get_binding_identifier().is_some_and(|id| id.name == name)
    });
    let first = found.next()?;
    found.next().is_none().then_some(first.init.as_ref()).flatten()
}

fn value(scope: &Scope, expression: &Expression, want: &Want, depth: usize) -> Option<Kind> {
    if depth > MAX_DEPTH {
        return None;
    }
    match expression.get_inner_expression() {
        Expression::ObjectExpression(object) => match want {
            Want::Whole => Some(Kind::Object),
            Want::Key(key) => property(scope, object, key, depth),
            Want::Index(_) => None,
        },
        Expression::ArrayExpression(array) => match want {
            Want::Whole => Some(Kind::Array),
            Want::Index(index) => {
                let before = array.elements.get(..=*index)?;
                if before.iter().any(|each| each.is_spread()) {
                    return None;
                }
                value(scope, before.last()?.as_expression()?, &Want::Whole, depth + 1)
            }
            Want::Key(_) => None,
        },
        Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_) => {
            (*want == Want::Whole).then_some(Kind::Function)
        }
        Expression::Identifier(identifier) => {
            let init = constant(scope, identifier.name.as_str())?;
            value(scope, init, want, depth + 1)
        }
        Expression::ConditionalExpression(either) => {
            let first = value(scope, &either.consequent, want, depth + 1)?;
            value(scope, &either.alternate, want, depth + 1).map(|_| first)
        }
        Expression::CallExpression(call) => {
            let Expression::Identifier(callee) = call.callee.without_parentheses() else { return None };
            let name = callee.name.as_str();
            if constant(scope, name).is_some() {
                return None;
            }
            named(scope.module, name, want, depth + 1)
        }
        _ => None,
    }
}

/// What the component's file and the files it imports say about the value `hook` returns.
pub fn hook(file: &ParsedFile, hook: &str, want: &Want) -> Option<Kind> {
    if !is_hook_name(hook) {
        return None;
    }
    named(Module { path: file.path, program: file.program }, hook, want, 0)
}
