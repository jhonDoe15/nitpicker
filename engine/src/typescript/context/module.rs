use super::members::{self, Reader};
use crate::context::{FileUnits, Member, MemberKind, Shape, Type, TypeKind, Visibility};
use crate::typescript::ParsedFile;
use oxc_ast::ast::{BindingPattern, Class, Declaration, ExportDefaultDeclarationKind, Expression};
use oxc_ast::ast::{ImportDeclarationSpecifier, Statement, VariableDeclaration, VariableDeclarationKind};
use oxc_span::GetSpan;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, PartialEq)]
pub enum Export {
    Local {
        exported: String,
        local: String,
    },
    From {
        exported: Option<String>,
        imported: Option<String>,
        source: String,
    },
}

#[derive(Clone, Copy, Debug)]
pub enum Declared {
    Type(usize),
    Member(usize),
}

pub struct Module {
    pub units: FileUnits,
    pub exports: Vec<Export>,
    pub declared: HashMap<String, Vec<Declared>>,
}

struct Builder<'r, 'a> {
    reader: Reader<'r, 'a>,
    types: Vec<Type>,
    functions: Vec<Member>,
    exports: Vec<Export>,
    declared: HashMap<String, Vec<Declared>>,
    loose: u32,
}

fn default_name(declaration: &ExportDefaultDeclarationKind) -> Option<String> {
    match declaration {
        ExportDefaultDeclarationKind::FunctionDeclaration(function) => function.id.as_ref(),
        ExportDefaultDeclarationKind::ClassDeclaration(class) => class.id.as_ref(),
        _ => None,
    }
    .map(|id| id.name.to_string())
}

fn bound(program: &[Statement<'_>]) -> HashSet<String> {
    let mut names = HashSet::new();
    for statement in program {
        let declaration = match statement {
            Statement::ImportDeclaration(import) => {
                names.extend(import.specifiers.iter().flatten().map(|it| it.local().name.to_string()));
                continue;
            }
            Statement::ExportDeclaration(export) => Some(&export.declaration),
            Statement::ExportDefaultDeclaration(export) => {
                names.extend(default_name(&export.declaration));
                continue;
            }
            _ => statement.as_declaration(),
        };
        match declaration {
            Some(Declaration::FunctionDeclaration(function)) => {
                names.extend(function.id.iter().map(|id| id.name.to_string()));
            }
            Some(Declaration::ClassDeclaration(class)) => {
                names.extend(class.id.iter().map(|id| id.name.to_string()));
            }
            Some(Declaration::TSEnumDeclaration(listed)) => {
                names.insert(listed.id.name.to_string());
            }
            Some(Declaration::VariableDeclaration(variables)) => {
                for declarator in &variables.declarations {
                    names.extend(
                        declarator
                            .id
                            .get_binding_identifiers()
                            .iter()
                            .map(|id| id.name.to_string()),
                    );
                }
            }
            _ => {}
        }
    }
    names
}

impl<'a> Builder<'_, 'a> {
    fn name(&mut self, local: &str, declared: Declared) {
        self.declared.entry(local.to_string()).or_default().push(declared);
    }

    fn export(&mut self, exported: &str, local: &str) {
        self.exports.push(Export::Local {
            exported: exported.to_string(),
            local: local.to_string(),
        });
    }

    fn member(&mut self, local: &str, member: Member) {
        self.name(local, Declared::Member(self.functions.len()));
        self.functions.push(member);
    }

    fn class(&mut self, local: &str, class: &Class<'a>) {
        let unit = members::class(&self.reader, local, class);
        self.name(local, Declared::Type(self.types.len()));
        self.types.push(unit);
    }

    fn variables(&mut self, variables: &VariableDeclaration<'a>) -> Vec<String> {
        let constant = variables.kind != VariableDeclarationKind::Let && variables.kind != VariableDeclarationKind::Var;
        let mut names = Vec::new();
        for declarator in &variables.declarations {
            let BindingPattern::BindingIdentifier(id) = &declarator.id else {
                self.loose += 1;
                names.extend(
                    declarator
                        .id
                        .get_binding_identifiers()
                        .iter()
                        .map(|id| id.name.to_string()),
                );
                continue;
            };
            let name = id.name.to_string();
            self.value(&name, declarator.init.as_ref(), constant, declarator.span().start);
            names.push(name);
        }
        names
    }

    fn value(&mut self, name: &str, value: Option<&Expression<'a>>, constant: bool, start: u32) {
        match value.map(Expression::without_parentheses) {
            Some(Expression::ObjectExpression(object)) if members::behaves(object) => {
                let unit = members::object(&self.reader, name, object);
                self.name(name, Declared::Type(self.types.len()));
                self.types.push(unit);
            }
            Some(Expression::ClassExpression(class)) => self.class(name, class),
            value => {
                let member = members::variable(&self.reader, name, value, constant, start);
                self.member(name, member);
            }
        }
    }

    fn declaration(&mut self, declaration: &Declaration<'a>) -> Vec<String> {
        match declaration {
            Declaration::FunctionDeclaration(function) => {
                let Some(id) = &function.id else { return Vec::new() };
                if function.body.is_none() {
                    return Vec::new();
                }
                let member = members::function(&self.reader, &id.name, function);
                self.member(&id.name, member);
                vec![id.name.to_string()]
            }
            Declaration::ClassDeclaration(class) => {
                let Some(id) = &class.id else { return Vec::new() };
                self.class(&id.name, class);
                vec![id.name.to_string()]
            }
            Declaration::VariableDeclaration(variables) => self.variables(variables),
            _ => Vec::new(),
        }
    }

    fn default_export(&mut self, declaration: &ExportDefaultDeclarationKind<'a>) {
        let name = "default";
        match declaration {
            ExportDefaultDeclarationKind::FunctionDeclaration(function) => {
                if function.body.is_none() {
                    return;
                }
                let local = function
                    .id
                    .as_ref()
                    .map_or_else(|| name.to_string(), |id| id.name.to_string());
                let member = members::function(&self.reader, &local, function);
                self.member(&local, member);
                self.export(name, &local);
            }
            ExportDefaultDeclarationKind::ClassDeclaration(class) => {
                let local = class
                    .id
                    .as_ref()
                    .map_or_else(|| name.to_string(), |id| id.name.to_string());
                self.class(&local, class);
                self.export(name, &local);
            }
            other => match other.as_expression() {
                Some(Expression::Identifier(local)) => self.export(name, &local.name),
                Some(value) => {
                    self.value(name, Some(value), true, value.span().start);
                    self.export(name, name);
                }
                None => {}
            },
        }
    }

    fn statement(&mut self, statement: &Statement<'a>) {
        match statement {
            Statement::ExportDeclaration(export) => {
                for name in self.declaration(&export.declaration) {
                    self.export(&name, &name);
                }
            }
            Statement::ExportNamedDeclaration(export) => {
                for specifier in &export.specifiers {
                    self.export(&specifier.exported.name(), &specifier.local.name());
                }
            }
            Statement::ExportFromDeclaration(export) => {
                for specifier in &export.specifiers {
                    self.exports.push(Export::From {
                        exported: Some(specifier.exported.name().to_string()),
                        imported: Some(specifier.local.name().to_string()),
                        source: text(export.source.value.as_str()),
                    });
                }
            }
            Statement::ExportAllDeclaration(export) => {
                let exported = export.exported.as_ref().map(|name| name.name().to_string());
                let source = text(export.source.value.as_str());
                self.exports.push(Export::From {
                    exported,
                    imported: None,
                    source,
                });
            }
            Statement::ExportDefaultDeclaration(export) => self.default_export(&export.declaration),
            Statement::ImportDeclaration(_) => {}
            other => match other.as_declaration() {
                Some(declaration) => {
                    self.declaration(declaration);
                }
                None => self.loose += 1 + members::statements_in(other),
            },
        }
    }
}

fn text(value: Option<&str>) -> String {
    value.unwrap_or_default().to_string()
}

fn through_imports(program: &[Statement], exports: &mut [Export]) {
    let mut imported: HashMap<String, (Option<String>, String)> = HashMap::new();
    for statement in program {
        let Statement::ImportDeclaration(import) = statement else {
            continue;
        };
        for specifier in import.specifiers.iter().flatten() {
            let name = match specifier {
                ImportDeclarationSpecifier::ImportSpecifier(named) => Some(named.imported.name().to_string()),
                ImportDeclarationSpecifier::ImportDefaultSpecifier(_) => Some("default".to_string()),
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(_) => None,
            };
            imported.insert(
                specifier.local().name.to_string(),
                (name, text(import.source.value.as_str())),
            );
        }
    }
    for export in exports {
        let Export::Local { exported, local } = export else {
            continue;
        };
        if let Some((name, source)) = imported.get(local.as_str()) {
            let exported = Some(exported.clone());
            *export = Export::From {
                exported,
                imported: name.clone(),
                source: source.clone(),
            };
        }
    }
}

pub fn of(file: &ParsedFile, relative: &str) -> Module {
    let program = &file.program.body;
    let names = bound(program);
    let mut builder = Builder {
        reader: Reader { file, bound: &names },
        types: Vec::new(),
        functions: Vec::new(),
        exports: Vec::new(),
        declared: HashMap::new(),
        loose: 0,
    };
    for statement in program {
        builder.statement(statement);
    }
    through_imports(program, &mut builder.exports);
    let Builder {
        mut types,
        mut functions,
        exports,
        mut declared,
        loose,
        ..
    } = builder;
    if loose > 0 {
        functions.push(Member {
            name: String::new(),
            kind: MemberKind::Initializer,
            line: 1,
            visibility: Visibility::Hidden,
            parameters: 0,
            statements: loose,
            is_abstract: false,
            overrides: false,
            entry: false,
            shape: Shape::Body,
        });
    }
    if !functions.is_empty() {
        let line = functions[0].line;
        for found in declared.values_mut().flatten() {
            if let Declared::Type(at) = found {
                *at += 1;
            }
        }
        types.insert(
            0,
            Type {
                name: String::new(),
                kind: TypeKind::Module,
                line,
                visibility: Visibility::Hidden,
                data: false,
                supertypes: Vec::new(),
                members: functions,
            },
        );
    }
    let units = FileUnits {
        file: relative.to_string(),
        package: String::new(),
        types,
    };
    Module {
        units,
        exports,
        declared,
    }
}
