//! Whether a query sends a request the project could answer in bulk: a path of its own server or a plain `fetch`
//! is reached from it, and no absolute URL. A package's own client writes neither, so it is left alone.
use super::super::find::{Body, Module, resolve};
use oxc_ast::ast::{CallExpression, Expression, Program, StringLiteral, TemplateLiteral};
use oxc_ast_visit::{Visit, walk};
use oxc_span::GetSpan;

const MAX_DEPTH: usize = 4;
const SENDERS: [&str; 2] = ["fetch", "axios"];
const LIBRARIES: [&str; 2] = ["@tanstack/react-query", "react-query"];

#[derive(Default)]
struct Read<'a> {
    callees: Vec<&'a str>,
    path: bool,
    absolute: bool,
}

impl Read<'_> {
    fn text(&mut self, text: &str) {
        let mut after = text.chars();
        let slash = after.next() == Some('/') && after.next().is_none_or(|next| next.is_ascii_alphabetic());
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
            self.path = self.path || after_base;
            if index == 0 {
                self.text(written);
            }
        }
        walk::walk_template_literal(self, template);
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
        for name in read.callees {
            match module.import(name) {
                Some((source, _)) if LIBRARIES.contains(&source) => {}
                Some((source, _)) if source == "axios" => self.path = true,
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

/// Module-level constants a request's arguments name, such as a base path.
fn constants<'a>(program: &'a Program<'a>) -> impl Iterator<Item = (&'a str, &'a Expression<'a>)> {
    program.body.iter().filter_map(|statement| statement.as_declaration()).flat_map(|declaration| {
        let variables = match declaration {
            oxc_ast::ast::Declaration::VariableDeclaration(variables) => Some(variables),
            _ => None,
        };
        variables.into_iter().flat_map(|variables| &variables.declarations).filter_map(|each| {
            Some((each.id.get_binding_identifier()?.name.as_str(), each.init.as_ref()?))
        })
    })
}

pub fn sent_by_project(module: Module, arguments: &[&Expression]) -> bool {
    let mut read = Read::default();
    for argument in arguments {
        read.visit_expression(argument);
        let written = argument.span().source_text(module.text);
        for (name, value) in constants(module.program) {
            if written.contains(&format!("${{{name}}}")) {
                read.visit_expression(value);
            }
        }
    }
    let mut reached = Reached::default();
    reached.follow(module, read, 0);
    reached.path && !reached.absolute
}
