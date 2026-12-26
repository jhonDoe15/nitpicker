//! Whether a query sends a request the project could answer in bulk: a path of its own server or a plain `fetch`
//! is reached from it, and no absolute URL. A package's own client writes neither, so it is left alone.
use super::super::find::{Body, Module, resolve};
use crate::typescript::resolve::{Modules, with_side_parsed};
use oxc_ast::ast::{
    BinaryExpression, CallExpression, Declaration, Expression, Statement, StringLiteral, TemplateLiteral,
};
use oxc_ast_visit::{Visit, walk};
use std::path::Path;

const MAX_DEPTH: usize = 4;
const SENDERS: [&str; 2] = ["fetch", "axios"];
const LIBRARIES: [&str; 2] = ["@tanstack/react-query", "react-query"];

#[derive(Default)]
struct Read<'a> {
    callees: Vec<&'a str>,
    path: bool,
    absolute: bool,
    /// Names a URL may start with.
    bases: Vec<&'a str>,
}

impl Read<'_> {
    fn text(&mut self, text: &str) {
        let mut after = text.chars();
        let slash = after.next() == Some('/') && after.next().is_some_and(|next| next.is_ascii_alphabetic());
        self.path = self.path || slash;
        self.absolute = self.absolute || text.starts_with("http://") || text.starts_with("https://");
    }
}

impl<'a> Visit<'a> for Read<'a> {
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        let mut callee = call.callee.get_inner_expression();
        while let Expression::StaticMemberExpression(member) = callee {
            callee = member.object.get_inner_expression();
        }
        if let Expression::Identifier(name) = callee {
            self.callees.push(name.name.as_str());
        }
        walk::walk_call_expression(self, call);
    }

    fn visit_string_literal(&mut self, literal: &StringLiteral<'a>) {
        self.text(literal.value.as_str().unwrap_or_default());
    }

    fn visit_template_literal(&mut self, template: &TemplateLiteral<'a>) {
        for (index, quasi) in template.quasis.iter().enumerate() {
            let written = quasi.value.raw.as_str();
            let after_base = index > 0 && written.starts_with('/');
            let before_value = index == 0 && written == "/" && template.quasis.len() > 1;
            self.path = self.path || after_base || before_value;
            if index == 0 {
                self.text(written);
            }
        }
        if let Some(Expression::Identifier(base)) = template.expressions.first() {
            self.bases.push(base.name.as_str());
        }
        walk::walk_template_literal(self, template);
    }

    fn visit_binary_expression(&mut self, binary: &BinaryExpression<'a>) {
        if let Expression::Identifier(base) = &binary.left {
            self.bases.push(base.name.as_str());
        }
        walk::walk_binary_expression(self, binary);
    }
}

#[derive(Default)]
struct Reached {
    path: bool,
    absolute: bool,
    seen: Vec<(String, String)>,
}

impl Reached {
    fn follow(&mut self, module: Module, read: Read, depth: usize) {
        self.path = self.path || read.path;
        self.absolute = self.absolute || read.absolute;
        for base in read.bases {
            let text = text_constant(module, base).unwrap_or_default();
            self.absolute = self.absolute || text.starts_with("http://") || text.starts_with("https://");
        }
        for name in read.callees {
            match module.import(name) {
                Some((source, _)) if LIBRARIES.contains(&source) => {}
                Some(("axios", _)) => self.path = true,
                None if SENDERS.contains(&name) => self.path = true,
                _ => self.function(module, name, depth),
            }
        }
    }

    fn function(&mut self, module: Module, name: &str, depth: usize) {
        let key = (module.path.to_string(), name.to_string());
        if depth >= MAX_DEPTH || self.seen.contains(&key) {
            return;
        }
        self.seen.push(key);
        resolve(module, name, &mut |found, callable| {
            let mut read = Read::default();
            match callable.body {
                Body::Block(body) => read.visit_function_body(body),
                Body::Expression(expression) => read.visit_expression(expression),
            }
            self.follow(found, read, depth + 1);
        });
    }
}

pub fn sent_by_project(module: Module, arguments: &[&Expression]) -> bool {
    let mut read = Read::default();
    for argument in arguments {
        read.visit_expression(argument);
    }
    let mut reached = Reached::default();
    reached.follow(module, read, 0);
    reached.path && !reached.absolute
}

fn written(module: Module, name: &str) -> Option<String> {
    let declarations = module.program.body.iter().filter_map(|statement| match statement {
        Statement::ExportDeclaration(export) => Some(&export.declaration),
        other => other.as_declaration(),
    });
    let init = declarations.into_iter().find_map(|declaration| {
        let Declaration::VariableDeclaration(variables) = declaration else {
            return None;
        };
        let named = |id: &oxc_ast::ast::BindingIdentifier| id.name == name;
        let found = variables
            .declarations
            .iter()
            .find(|each| each.id.get_binding_identifier().is_some_and(named));
        found?.init.as_ref()
    })?;
    match init.get_inner_expression() {
        Expression::StringLiteral(literal) => literal.value.as_str().map(str::to_string),
        Expression::TemplateLiteral(template) => template.quasis.first().map(|quasi| quasi.value.raw.to_string()),
        _ => None,
    }
}

/// The text a constant name starts with, declared in the module or imported from a project file.
pub fn text_constant(module: Module, name: &str) -> Option<String> {
    let Some((source, exported)) = module.import(name) else {
        return written(module, name);
    };
    let file = Modules::shared().followed(source, Path::new(module.path))?;
    let path = file.to_string_lossy().into_owned();
    let text = crate::engine::encoding::read_typescript(&file).ok()?;
    with_side_parsed(&path, &text, |parsed| written(Module::of(parsed), exported)).flatten()
}
