use oxc_ast::ast::{Class, Declaration, ExportDefaultDeclarationKind, Expression, Function};
use oxc_ast::ast::{ImportDeclarationSpecifier, Program, Statement, VariableDeclarator};
use oxc_semantic::Semantic;
use oxc_span::{GetSpan, Span};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Clone, Copy)]
pub enum Top<'a> {
    Function(&'a Function<'a>),
    Class(&'a Class<'a>),
    Variable(&'a VariableDeclarator<'a>),
    Expression(&'a Expression<'a>),
}

impl GetSpan for Top<'_> {
    fn span(&self) -> Span {
        match self {
            Top::Function(function) => function.span,
            Top::Class(class) => class.span,
            Top::Variable(declarator) => declarator.span,
            Top::Expression(expression) => expression.span(),
        }
    }
}

#[derive(Clone)]
pub struct Import {
    pub source: String,
    pub name: Option<String>,
}

pub(super) enum Export {
    Local(String),
    From(String, Option<String>),
}

pub struct Module<'a> {
    pub path: PathBuf,
    pub text: &'a str,
    pub program: &'a Program<'a>,
    pub semantic: Semantic<'a>,
    pub imports: HashMap<String, Import>,
    pub tops: HashMap<String, Top<'a>>,
    pub(super) exports: HashMap<String, Export>,
    pub(super) stars: Vec<String>,
}

fn name_of(declaration: &Declaration) -> Option<String> {
    match declaration {
        Declaration::FunctionDeclaration(function) => function.id.as_ref().map(|id| id.name.to_string()),
        Declaration::ClassDeclaration(class) => class.id.as_ref().map(|id| id.name.to_string()),
        _ => None,
    }
}

impl<'a> Module<'a> {
    fn declare(&mut self, declaration: &'a Declaration<'a>, exported: bool) {
        let names: Vec<String> = match declaration {
            Declaration::FunctionDeclaration(function) => {
                let name = name_of(declaration);
                name.iter().for_each(|name| {
                    self.tops.insert(name.clone(), Top::Function(function));
                });
                name.into_iter().collect()
            }
            Declaration::ClassDeclaration(class) => {
                let name = name_of(declaration);
                name.iter().for_each(|name| {
                    self.tops.insert(name.clone(), Top::Class(class));
                });
                name.into_iter().collect()
            }
            Declaration::VariableDeclaration(variables) => {
                let mut names = Vec::new();
                for declarator in &variables.declarations {
                    for id in declarator.id.get_binding_identifiers() {
                        self.tops.insert(id.name.to_string(), Top::Variable(declarator));
                        names.push(id.name.to_string());
                    }
                }
                names
            }
            _ => Vec::new(),
        };
        if exported {
            for name in names {
                self.exports.insert(name.clone(), Export::Local(name));
            }
        }
    }

    fn import(&mut self, statement: &'a Statement<'a>) {
        let Statement::ImportDeclaration(import) = statement else {
            return;
        };
        let Some(source) = import.source.value.as_str() else {
            return;
        };
        for specifier in import.specifiers.iter().flatten() {
            let name = match specifier {
                ImportDeclarationSpecifier::ImportSpecifier(specifier) => Some(specifier.imported.name().to_string()),
                ImportDeclarationSpecifier::ImportDefaultSpecifier(_) => Some("default".to_string()),
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(_) => None,
            };
            let found = Import {
                source: source.to_string(),
                name,
            };
            self.imports.insert(specifier.local().name.to_string(), found);
        }
    }

    fn default(&mut self, declaration: &'a ExportDefaultDeclarationKind<'a>) {
        let local = match declaration {
            ExportDefaultDeclarationKind::FunctionDeclaration(function) => {
                let local = function
                    .id
                    .as_ref()
                    .map_or("default".to_string(), |id| id.name.to_string());
                self.tops.insert(local.clone(), Top::Function(function));
                local
            }
            ExportDefaultDeclarationKind::ClassDeclaration(class) => {
                let local = class
                    .id
                    .as_ref()
                    .map_or("default".to_string(), |id| id.name.to_string());
                self.tops.insert(local.clone(), Top::Class(class));
                local
            }
            other => match other.as_expression() {
                Some(Expression::Identifier(identifier)) => identifier.name.to_string(),
                Some(value) => {
                    self.tops.insert("default".to_string(), Top::Expression(value));
                    "default".to_string()
                }
                None => return,
            },
        };
        self.exports.insert("default".to_string(), Export::Local(local));
    }

    pub(super) fn statement(&mut self, statement: &'a Statement<'a>) {
        match statement {
            Statement::ImportDeclaration(_) => self.import(statement),
            Statement::ExportDeclaration(export) => self.declare(&export.declaration, true),
            Statement::ExportDefaultDeclaration(export) => self.default(&export.declaration),
            Statement::ExportNamedDeclaration(export) => {
                for specifier in &export.specifiers {
                    let local = specifier.local.name().to_string();
                    self.exports
                        .insert(specifier.exported.name().to_string(), Export::Local(local));
                }
            }
            Statement::ExportFromDeclaration(export) => {
                let Some(source) = export.source.value.as_str() else {
                    return;
                };
                for specifier in &export.specifiers {
                    let local = Some(specifier.local.name().to_string());
                    let found = Export::From(source.to_string(), local);
                    self.exports.insert(specifier.exported.name().to_string(), found);
                }
            }
            Statement::ExportAllDeclaration(export) => {
                let Some(source) = export.source.value.as_str() else {
                    return;
                };
                match &export.exported {
                    Some(name) => {
                        let found = Export::From(source.to_string(), None);
                        self.exports.insert(name.name().to_string(), found);
                    }
                    None => self.stars.push(source.to_string()),
                }
            }
            Statement::ExpressionStatement(statement) => self.common_js(&statement.expression),
            other => {
                if let Some(declaration) = other.as_declaration() {
                    self.declare(declaration, false);
                }
            }
        }
    }

    fn common_js(&mut self, expression: &'a Expression<'a>) {
        let Expression::AssignmentExpression(assigned) = expression else {
            return;
        };
        let target = assigned.left.span().source_text(self.text);
        let name = match target
            .strip_prefix("exports.")
            .or_else(|| target.strip_prefix("module.exports."))
        {
            Some(name) => name,
            None if target == "module.exports" => "default",
            None => return,
        };
        let local = format!("exports {name}");
        self.tops.insert(local.clone(), Top::Expression(&assigned.right));
        self.exports.insert(name.to_string(), Export::Local(local));
    }

    pub fn exported_names(&self) -> impl Iterator<Item = (&str, &str)> {
        self.exports.iter().filter_map(|(name, export)| match export {
            Export::Local(local) => Some((name.as_str(), local.as_str())),
            Export::From(..) => None,
        })
    }
}
