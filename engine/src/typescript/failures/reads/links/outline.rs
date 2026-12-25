//! What a file declares at its top level, by name, with where the bodies of its functions stand.
use super::stopping::{never_returns, stops};
use crate::typescript::ParsedFile;
use crate::typescript::failures::calls::view::{View, view};
use crate::typescript::nest::names::Links;
use oxc_ast::ast::{
    Class, ClassElement, Declaration, ExportDefaultDeclarationKind, Expression, Function, Statement,
    VariableDeclaration,
};
use oxc_span::{GetSpan, Span};
use std::collections::{HashMap, HashSet};

pub struct Outline {
    pub text: String,
    pub links: Links,
    /// Functions by name, and methods as `Class.method`.
    pub functions: HashMap<String, Span>,
    /// Those of them that never return.
    pub stopping: HashSet<String>,
    pub classes: Vec<String>,
    /// Constants that hold an object of a class.
    pub objects: HashMap<String, String>,
}

/// The class that `new Shares()` makes an object of.
pub fn class_made(value: &Expression) -> Option<String> {
    match view(value) {
        View::Other(Expression::NewExpression(made)) => {
            made.callee.get_identifier_reference().map(|name| name.name.to_string())
        }
        _ => None,
    }
}

impl Outline {
    pub fn of(parsed: &ParsedFile) -> Outline {
        let mut outline = Outline {
            text: parsed.text.to_string(),
            links: Links::of(parsed),
            functions: HashMap::new(),
            stopping: HashSet::new(),
            classes: Vec::new(),
            objects: HashMap::new(),
        };
        for statement in &parsed.program.body {
            match statement {
                Statement::ExportDeclaration(export) => outline.declaration(&export.declaration),
                Statement::ExportDefaultDeclaration(export) => match &export.declaration {
                    ExportDefaultDeclarationKind::FunctionDeclaration(function) => {
                        let name = function.id.as_ref().map_or("default", |name| name.name.as_str());
                        outline.declared(name, function);
                    }
                    ExportDefaultDeclarationKind::ClassDeclaration(class) => outline.class(class),
                    other => {
                        if let Some(value) = other.as_expression() {
                            outline.value("default", value);
                        }
                    }
                },
                other => {
                    if let Some(declaration) = other.as_declaration() {
                        outline.declaration(declaration);
                    }
                }
            }
        }
        outline
    }

    fn function(&mut self, name: &str, span: Span) {
        self.functions.insert(name.to_string(), span);
        if name == "default" {
            self.links
                .exports
                .entry("default".to_string())
                .or_insert_with(|| "default".to_string());
        }
    }

    fn declared(&mut self, name: &str, function: &Function) {
        self.function(name, function.span);
        self.stopping.extend(never_returns(function).then(|| name.to_string()));
    }

    fn declaration(&mut self, declaration: &Declaration) {
        match declaration {
            Declaration::FunctionDeclaration(function) => {
                if let Some(name) = &function.id {
                    self.declared(&name.name, function);
                }
            }
            Declaration::ClassDeclaration(class) => self.class(class),
            Declaration::VariableDeclaration(variables) => self.variables(variables),
            _ => {}
        }
    }

    fn variables(&mut self, variables: &VariableDeclaration) {
        for each in &variables.declarations {
            if let (Some(name), Some(value)) = (each.id.get_identifier_name(), &each.init) {
                self.value(&name, value);
            }
        }
    }

    fn value(&mut self, name: &str, value: &Expression) {
        let value = value.get_inner_expression();
        if value.is_function() {
            self.function(name, value.span());
            self.stopping.extend(stops(value).then(|| name.to_string()));
        } else if let Some(class) = class_made(value) {
            self.objects.insert(name.to_string(), class);
        }
    }

    fn class(&mut self, class: &Class) {
        let name = class.id.as_ref().map_or("default", |name| name.name.as_str());
        self.classes.push(name.to_string());
        for element in &class.body.body {
            let method = match element {
                ClassElement::MethodDefinition(method) => {
                    Some((&method.key, method.value.span, never_returns(&method.value)))
                }
                ClassElement::PropertyDefinition(property) => {
                    let value = property.value.as_ref().map(Expression::get_inner_expression);
                    value
                        .filter(|value| value.is_function())
                        .map(|value| (&property.key, value.span(), stops(value)))
                }
                _ => None,
            };
            if let Some((key, span, stops)) = method
                && let Some(method) = key.name()
                && let Some(method) = method.as_str()
            {
                let name = format!("{name}.{method}");
                self.stopping.extend(stops.then(|| name.clone()));
                self.functions.insert(name, span);
            }
        }
    }
}
