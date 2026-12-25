//! What the narrowing reads from the tree of a file: the functions the check would look at, the types their members
//! can be declared in, and the names under which a declaration is passed on.
use super::modules::Modules;
use crate::typescript::ParsedFile;
use crate::typescript::typed::unused_api::syntax::{is_component_name, is_options_name, is_options_type};
use oxc_ast::ast::{
    BindingPattern, CallExpression, Class, Declaration, ExportDefaultDeclaration, ExportDefaultDeclarationKind,
    ExportFromDeclaration, ExportSpecifier, Expression, FormalParameters, Function, ImportDeclaration,
    ImportDeclarationSpecifier, Program, Statement, TSExportAssignment, TSInterfaceDeclaration, TSType,
    TSTypeAliasDeclaration, TSTypeAnnotation, TSTypeName, VariableDeclarator,
};
use oxc_ast_visit::{Visit, walk};
use oxc_span::{GetSpan, Span};

pub const DEFAULT: &str = "default";

#[derive(Default, Debug, PartialEq)]
pub struct Facts {
    /// Functions and components whose callers the check may look for.
    pub candidates: Vec<String>,
    pub has_component: bool,
    /// Interfaces and type aliases, which stop being checked once a second place names them.
    pub types: Vec<String>,
    pub renames: Vec<Rename>,
    /// The text around the checked parameter of each candidate that can say what its type is.
    pub parameters: Vec<String>,
    /// Top-level declarations and types by name, with their text.
    pub declared: Vec<(String, String)>,
    /// Names imported from other packages of the workspace.
    pub foreign: Vec<String>,
}

/// Another name for the thing a name stands for.
#[derive(Debug, PartialEq)]
pub struct Rename {
    pub from: String,
    pub to: String,
    /// Whether other files can meet the new name.
    pub leaves_file: bool,
}

fn wrapper_argument<'e, 'a>(call: &'e CallExpression<'a>) -> Option<&'e Expression<'a>> {
    let name = match call.callee.get_inner_expression() {
        Expression::Identifier(identifier) => identifier.name.as_str(),
        Expression::StaticMemberExpression(member) => member.property.name.as_str(),
        _ => return None,
    };
    matches!(name, "memo" | "forwardRef").then(|| call.arguments.first()?.as_expression()).flatten()
}

/// What an expression stands for once `memo(...)` and `forwardRef(...)` around it are taken off.
fn inner<'e, 'a>(expression: &'e Expression<'a>) -> &'e Expression<'a> {
    let mut found = expression.get_inner_expression();
    while let Expression::CallExpression(call) = found {
        match wrapper_argument(call) {
            Some(argument) => found = argument.get_inner_expression(),
            None => break,
        }
    }
    found
}

fn named(expression: &Expression) -> Option<String> {
    match inner(expression) {
        Expression::Identifier(identifier) => Some(identifier.name.to_string()),
        Expression::StaticMemberExpression(member) => Some(member.property.name.to_string()),
        _ => None,
    }
}

fn parameters_of<'e, 'a>(expression: &'e Expression<'a>) -> Option<&'e FormalParameters<'a>> {
    match inner(expression) {
        Expression::ArrowFunctionExpression(function) => Some(&function.params),
        Expression::FunctionExpression(function) => Some(&function.params),
        _ => None,
    }
}

fn type_name(name: &TSTypeName) -> String {
    match name {
        TSTypeName::IdentifierReference(identifier) => identifier.name.to_string(),
        TSTypeName::QualifiedName(name) => name.right.name.to_string(),
        TSTypeName::ThisExpression(_) => String::new(),
    }
}

fn is_options(pattern: &BindingPattern, annotation: Option<&TSTypeAnnotation>) -> bool {
    let by_name = match pattern {
        BindingPattern::ObjectPattern(_) => true,
        BindingPattern::BindingIdentifier(identifier) => is_options_name(&identifier.name),
        _ => false,
    };
    let written = annotation.map(|annotation| &annotation.type_annotation);
    by_name
        || matches!(written, Some(TSType::TSTypeReference(reference)) if is_options_type(&type_name(&reference.type_name)))
}

/// The place of each parameter, with whether it looks like an options bag.
fn places(parameters: &FormalParameters) -> Vec<(Span, bool)> {
    let items =
        parameters.items.iter().map(|item| (item.span, is_options(&item.pattern, item.type_annotation.as_deref())));
    let rest = parameters
        .rest
        .iter()
        .map(|rest| (rest.span, is_options(&rest.rest.argument, rest.type_annotation.as_deref())));
    items.chain(rest).collect()
}

struct Reader<'f, 'a> {
    facts: Facts,
    components: bool,
    modules: &'f Modules,
    parsed: &'f ParsedFile<'a>,
}

impl Reader<'_, '_> {
    fn text(&self, span: Span) -> String {
        self.parsed.slice(span.start, span.end).to_string()
    }

    /// `around` is the statement that holds the function, whose own text can give the parameter its type.
    fn function(&mut self, name: &str, parameters: &FormalParameters, around: Option<(Span, Span)>) {
        let places = places(parameters);
        let is_component = self.components && is_component_name(name);
        let checked = if is_component { places.first() } else { places.iter().find(|(_, is_options)| *is_options) };
        let Some((checked, _)) = checked else { return };
        self.facts.has_component |= is_component;
        self.facts.candidates.push(name.to_string());
        self.facts.parameters.push(self.text(*checked));
        if let Some((outer, function)) = around {
            self.facts.parameters.push(self.text(Span::new(outer.start, function.start)));
            self.facts.parameters.push(self.text(Span::new(function.end, outer.end)));
        }
    }

    fn rename(&mut self, from: Option<String>, to: &str, leaves_file: bool) {
        self.facts.renames.extend(from.map(|from| Rename { from, to: to.to_string(), leaves_file }));
    }

    fn declare(&mut self, name: &str, span: Span) {
        let text = self.text(span);
        self.facts.declared.push((name.to_string(), text));
    }

    fn top_level(&mut self, program: &Program) {
        for statement in &program.body {
            match statement {
                Statement::FunctionDeclaration(function) => self.declared(function),
                Statement::VariableDeclaration(variables) => self.variables(&variables.declarations),
                Statement::ClassDeclaration(class) => self.class(class),
                Statement::ExportDeclaration(export) => match &export.declaration {
                    Declaration::FunctionDeclaration(function) => self.declared(function),
                    Declaration::VariableDeclaration(variables) => self.variables(&variables.declarations),
                    Declaration::ClassDeclaration(class) => self.class(class),
                    _ => {}
                },
                _ => {}
            }
        }
    }

    fn class(&mut self, class: &Class) {
        if let Some(name) = class.id.as_ref() {
            self.declare(&name.name, class.span);
        }
    }

    fn declared(&mut self, function: &Function) {
        if let Some(name) = function.id.as_ref() {
            self.function(&name.name, &function.params, None);
            self.declare(&name.name, function.span);
        }
    }

    fn variables(&mut self, declarations: &[VariableDeclarator]) {
        for declaration in declarations {
            for name in declaration.id.get_binding_identifiers() {
                self.declare(&name.name, declaration.span);
            }
            if let (BindingPattern::BindingIdentifier(name), Some(value)) = (&declaration.id, &declaration.init) {
                if let Some(parameters) = parameters_of(value) {
                    self.function(&name.name, parameters, Some((declaration.span, inner(value).span())));
                }
            }
        }
    }
}

impl<'a> Visit<'a> for Reader<'_, 'a> {
    fn visit_ts_interface_declaration(&mut self, it: &TSInterfaceDeclaration<'a>) {
        self.facts.types.push(it.id.name.to_string());
        self.declare(&it.id.name, it.span);
    }

    fn visit_ts_type_alias_declaration(&mut self, it: &TSTypeAliasDeclaration<'a>) {
        self.facts.types.push(it.id.name.to_string());
        self.declare(&it.id.name, it.span);
    }

    fn visit_import_declaration(&mut self, it: &ImportDeclaration<'a>) {
        let source = self.parsed.halves.string(it.source.value);
        if !self.modules.may_be_workspace(&source) {
            return;
        }
        for specifier in it.specifiers.iter().flatten() {
            if !source.starts_with('.') {
                self.facts.foreign.push(specifier.local().name.to_string());
            }
            match specifier {
                ImportDeclarationSpecifier::ImportSpecifier(named) => {
                    self.rename(Some(named.imported.name().to_string()), &named.local.name, false)
                }
                ImportDeclarationSpecifier::ImportDefaultSpecifier(default) => {
                    self.rename(Some(DEFAULT.to_string()), &default.local.name, false)
                }
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(_) => {}
            }
        }
    }

    fn visit_export_from_declaration(&mut self, it: &ExportFromDeclaration<'a>) {
        if self.modules.may_be_workspace(&self.parsed.halves.string(it.source.value)) {
            walk::walk_export_from_declaration(self, it);
        }
    }

    fn visit_export_specifier(&mut self, it: &ExportSpecifier<'a>) {
        self.rename(Some(it.local.name().to_string()), &it.exported.name(), true);
    }

    fn visit_variable_declarator(&mut self, it: &VariableDeclarator<'a>) {
        if let (BindingPattern::BindingIdentifier(name), Some(Expression::CallExpression(_))) =
            (&it.id, it.init.as_ref().map(Expression::get_inner_expression))
        {
            self.rename(it.init.as_ref().and_then(named), &name.name, true);
        }
        walk::walk_variable_declarator(self, it);
    }

    fn visit_export_default_declaration(&mut self, it: &ExportDefaultDeclaration<'a>) {
        match &it.declaration {
            ExportDefaultDeclarationKind::FunctionDeclaration(function) => {
                self.function(DEFAULT, &function.params, None);
                self.declared(function);
                self.rename(function.id.as_ref().map(|name| name.name.to_string()), DEFAULT, true);
            }
            ExportDefaultDeclarationKind::TSInterfaceDeclaration(interface) => {
                self.rename(Some(interface.id.name.to_string()), DEFAULT, true)
            }
            other => {
                if let Some(value) = other.as_expression() {
                    if let Some(parameters) = parameters_of(value) {
                        self.function(DEFAULT, parameters, Some((it.span, inner(value).span())));
                    }
                    self.rename(named(value), DEFAULT, true);
                }
            }
        }
        walk::walk_export_default_declaration(self, it);
    }

    fn visit_ts_export_assignment(&mut self, it: &TSExportAssignment<'a>) {
        self.rename(named(&it.expression), DEFAULT, true);
    }
}

/// The facts of a parsed file; `components` says whether its functions can be React components.
pub fn read(parsed: &ParsedFile, components: bool, modules: &Modules) -> Facts {
    let mut reader = Reader { facts: Facts::default(), components, modules, parsed };
    reader.top_level(parsed.program);
    reader.visit_program(parsed.program);
    reader.facts.renames.retain(|rename| rename.from != rename.to || rename.leaves_file);
    reader.facts
}
