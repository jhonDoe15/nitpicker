//! The module graph of an application: from its root module through `imports`, to the classes that the modules name as
//! `controllers` and `providers`, and the classes those extend. A module built by a call, such as `forRoot()`, is read
//! by its class, and what such a call adds while the application runs is not seen.
use super::names::{Files, Links, Source};
use crate::typescript::ParsedFile;
use crate::typescript::resolve::{Modules, with_side_parsed};
use oxc_ast::ast::{
    Argument, ArrayExpressionElement, Class, Declaration, ExportDefaultDeclarationKind, Expression, ObjectExpression,
    ObjectPropertyKind, Statement,
};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

#[derive(Default)]
struct Declared {
    base: Option<String>,
    imports: Vec<String>,
    members: Vec<String>,
    /// The imports that a call on a class builds.
    built: Vec<String>,
    /// A list of the module holds something computed, which may name more than what is read.
    is_computed: bool,
}

pub struct ModuleFile {
    path: PathBuf,
    links: Links,
    classes: HashMap<String, Declared>,
}

/// The class an entry of `imports`, `controllers` or `providers` names.
pub fn class_name(expression: &Expression) -> Option<String> {
    match expression.get_inner_expression() {
        Expression::Identifier(name) => Some(name.name.to_string()),
        Expression::CallExpression(call) => match &call.callee {
            Expression::Identifier(helper) if helper.name == "forwardRef" => {
                let Some(Argument::ArrowFunctionExpression(arrow)) = call.arguments.first() else {
                    return None;
                };
                class_name(arrow.get_expression()?)
            }
            Expression::StaticMemberExpression(member) => class_name(&member.object),
            _ => None,
        },
        Expression::ObjectExpression(object) => property(object, "useClass").and_then(class_name),
        _ => None,
    }
}

/// The class that a call such as `X.forRoot()`, or an object such as `{ module: X }`, builds a module of.
fn built(expression: &Expression) -> Option<String> {
    match expression.get_inner_expression() {
        Expression::CallExpression(call) => match &call.callee {
            Expression::StaticMemberExpression(member) => class_name(&member.object),
            _ => None,
        },
        Expression::ObjectExpression(object) => property(object, "module").and_then(class_name),
        _ => None,
    }
}

fn property<'a, 'b>(object: &'b ObjectExpression<'a>, key: &str) -> Option<&'b Expression<'a>> {
    object.properties.iter().find_map(|property| match property {
        ObjectPropertyKind::ObjectProperty(property)
            if property
                .key
                .static_name()
                .is_some_and(|name| name.as_str() == Some(key)) =>
        {
            Some(&property.value)
        }
        _ => None,
    })
}

/// The entries of one list of a module, and whether all of it is written out.
fn listed<'a, 'b>(object: &'b ObjectExpression<'a>, key: &str) -> (Vec<&'b Expression<'a>>, bool) {
    let Some(value) = property(object, key) else {
        return (Vec::new(), true);
    };
    let Expression::ArrayExpression(list) = value.get_inner_expression() else {
        return (Vec::new(), false);
    };
    let entries: Vec<_> = list
        .elements
        .iter()
        .filter_map(ArrayExpressionElement::as_expression)
        .collect();
    let is_whole = entries.len() == list.elements.len();
    (entries, is_whole)
}

/// An entry that says what it is without running the application.
fn is_written(entry: &Expression) -> bool {
    match entry.get_inner_expression() {
        Expression::Identifier(_) | Expression::ObjectExpression(_) => true,
        Expression::CallExpression(call) => {
            matches!(&call.callee, Expression::Identifier(helper) if helper.name == "forwardRef")
        }
        _ => false,
    }
}

fn module(object: &ObjectExpression, declared: &mut Declared) {
    let (imports, mut is_whole) = listed(object, "imports");
    for entry in imports {
        declared.imports.extend(class_name(entry).or_else(|| built(entry)));
        is_whole &= is_written(entry) || built(entry).is_some();
    }
    for key in ["controllers", "providers"] {
        let (members, is_all) = listed(object, key);
        is_whole &= is_all && members.iter().all(|entry| is_written(entry));
        declared.members.extend(members.into_iter().filter_map(class_name));
    }
    declared.built = listed(object, "imports").0.into_iter().filter_map(built).collect();
    declared.is_computed = !is_whole;
}

fn declared(class: &Class) -> Declared {
    let base = class
        .heritage
        .as_ref()
        .and_then(|heritage| class_name(&heritage.expression));
    let mut found = Declared {
        base,
        ..Declared::default()
    };
    for decorator in &class.decorators {
        let Expression::CallExpression(call) = &decorator.expression else {
            continue;
        };
        if !matches!(&call.callee, Expression::Identifier(name) if name.name == "Module") {
            continue;
        }
        match call.arguments.first().and_then(Argument::as_expression) {
            Some(Expression::ObjectExpression(object)) => module(object, &mut found),
            Some(_) => found.is_computed = true,
            None => {}
        }
    }
    found
}

/// The class a statement declares.
pub fn class_of<'a, 'b>(statement: &'b Statement<'a>) -> Option<&'b Class<'a>> {
    match statement {
        Statement::ClassDeclaration(class) => Some(class),
        Statement::ExportDeclaration(export) => match &export.declaration {
            Declaration::ClassDeclaration(class) => Some(class),
            _ => None,
        },
        Statement::ExportDefaultDeclaration(export) => match &export.declaration {
            ExportDefaultDeclarationKind::ClassDeclaration(class) => Some(class),
            _ => None,
        },
        _ => None,
    }
}

impl ModuleFile {
    fn of(parsed: &ParsedFile, path: &Path) -> ModuleFile {
        let classes = parsed.program.body.iter().filter_map(class_of);
        let named = classes.filter_map(|class| Some((class.id.as_ref()?.name.to_string(), declared(class))));
        ModuleFile {
            path: path.to_path_buf(),
            links: Links::of(parsed),
            classes: named.collect(),
        }
    }
}

impl Source for ModuleFile {
    fn read(path: &Path, text: &str) -> Option<ModuleFile> {
        with_side_parsed(&path.to_string_lossy(), text, |parsed| ModuleFile::of(parsed, path))
    }
    fn path(&self) -> &Path {
        &self.path
    }
    fn links(&self) -> &Links {
        &self.links
    }
    fn declares(&self, name: &str) -> bool {
        self.classes.contains_key(name)
    }
}

/// What the module graph of one application names.
#[derive(Default)]
pub struct Members {
    /// The controllers, providers and their base classes, each with the file that declares it.
    pub classes: HashSet<(PathBuf, String)>,
    /// The root module or a module of the project is not found, or a list holds something computed.
    pub is_partial: bool,
}

/// `name` is imported from a package, whose modules say nothing about the project's own classes.
fn is_from_package(file: &ModuleFile, name: &str) -> bool {
    let imported = file.links.imports.get(name);
    imported.is_some_and(|import| Modules::shared().names_library(&import.source, &file.path))
}

/// The members of the application whose root module is `root` as written in `file`.
pub fn members(files: &Files<ModuleFile>, file: &Path, root: &str) -> Members {
    let mut found = Members::default();
    let start = files.file(file).and_then(|file| files.declaration(&file, root));
    found.is_partial = start.is_none();
    let mut modules: Vec<(Rc<ModuleFile>, String)> = start.into_iter().collect();
    let mut seen = HashSet::new();
    while let Some((file, name)) = modules.pop() {
        if !seen.insert((file.path.clone(), name.clone())) {
            continue;
        }
        let module = &file.classes[&name];
        found.is_partial |= module.is_computed;
        found.is_partial |= module.built.iter().any(|name| !is_from_package(&file, name));
        for import in &module.imports {
            match files.declaration(&file, import) {
                Some(next) => modules.push(next),
                None => found.is_partial |= !is_from_package(&file, import),
            }
        }
        let mut open: Vec<(Rc<ModuleFile>, String)> = module
            .members
            .iter()
            .filter_map(|member| files.declaration(&file, member))
            .collect();
        while let Some((file, name)) = open.pop() {
            if !found.classes.insert((file.path.clone(), name.clone())) {
                continue;
            }
            let base = file.classes[&name].base.as_ref();
            open.extend(base.and_then(|base| files.declaration(&file, base)));
        }
    }
    found
}
