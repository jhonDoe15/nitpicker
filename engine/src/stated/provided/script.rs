use super::Copy;
use super::catalogue::{CATALOGUE, Entry, Parameter, script_key};
use super::sizes::Sizes;
use crate::typescript::ParsedFile;
use oxc_ast::ast::{
    ArrowFunctionBody, ArrowFunctionExpression, BindingPattern, ExportDeclaration, ExportDefaultDeclaration,
    Expression, FormalParameters, Function, MethodDefinition, MethodDefinitionKind, PropertyKey, TSAccessibility,
    VariableDeclarator,
};
use oxc_ast_visit::{Visit, walk};
use oxc_semantic::SemanticBuilder;
use oxc_span::{GetSpan, Span};
use oxc_syntax::symbol::SymbolId;

const LONGEST: usize = 700;

enum Callable<'n> {
    Function(Option<SymbolId>),
    Method(&'n str),
}

struct Reader<'r, 'a> {
    file: &'r ParsedFile<'a>,
    sizes: Sizes<'r, 'a>,
    place: &'r dyn Fn(u32) -> (usize, usize),
    exported: bool,
    copies: &'r mut Vec<Copy>,
}

fn closes_last(written: &str) -> bool {
    let mut depth = 0;
    let end = written.char_indices().find(|(_, character)| {
        depth += i32::from(*character == '<') - i32::from(*character == '>');
        *character == '>' && depth == 0
    });
    end.is_some_and(|(at, _)| at + 1 == written.len())
}

fn fits(written: &str, wanted: Parameter) -> bool {
    let list = ["Array<", "ReadonlyArray<"]
        .iter()
        .any(|start| written.starts_with(start))
        && closes_last(written);
    match wanted {
        Parameter::Text => written == "string",
        Parameter::Size => written == "number",
        Parameter::List => (written.ends_with("[]") && !written.contains(['|', '&'])) || list,
    }
}

impl<'a> Reader<'_, 'a> {
    fn text(&self, span: Span) -> &str {
        self.file.slice(span.start, span.end)
    }

    fn parameters(&self, parameters: &FormalParameters) -> Option<Vec<(String, String)>> {
        let plain = |parameter: &oxc_ast::ast::FormalParameter| {
            let BindingPattern::BindingIdentifier(name) = &parameter.pattern else {
                return None;
            };
            let written = parameter.type_annotation.as_ref()?.type_annotation.span();
            let simple = !parameter.optional && parameter.initializer.is_none();
            simple.then(|| (name.name.to_string(), self.text(written).to_string()))
        };
        parameters
            .rest
            .is_none()
            .then(|| parameters.items.iter().map(plain).collect())?
    }

    fn used_soundly(&self, entry: &Entry, callable: &Callable) -> bool {
        let Some(at) = entry.parameters.iter().position(|one| *one == Parameter::Size) else {
            return true;
        };
        match callable {
            Callable::Function(Some(symbol)) => !self.exported && self.sizes.function(*symbol, at),
            Callable::Function(None) => false,
            Callable::Method(name) => self.sizes.method(name, at),
        }
    }

    fn read(&mut self, name: &str, start: u32, callable: &Callable, parameters: &FormalParameters, body: String) {
        if body.len() > LONGEST {
            return;
        }
        let mut hinted = CATALOGUE
            .script
            .iter()
            .enumerate()
            .filter(|(_, entry)| entry.hinted(&body))
            .peekable();
        if hinted.peek().is_none() {
            return;
        }
        let Some(written) = self.parameters(parameters) else {
            return;
        };
        let names: Vec<&str> = written.iter().map(|(name, _)| name.as_str()).collect();
        let Some(key) = script_key(&format!("({}) => {body}", names.join(", "))) else {
            return;
        };
        let typed = |entry: &Entry| {
            entry.parameters.len() == written.len()
                && entry
                    .parameters
                    .iter()
                    .zip(&written)
                    .all(|(wanted, (_, kind))| fits(kind, *wanted))
        };
        let found = hinted.find(|(_, entry)| entry.matches(&key) && typed(entry));
        if let Some((entry, _)) = found.filter(|(_, entry)| self.used_soundly(entry, callable)) {
            let (line, column) = (self.place)(start);
            self.copies.push(Copy {
                entry,
                name: name.to_string(),
                line,
                column,
            });
        }
    }

    fn function(&mut self, name: &str, start: u32, callable: &Callable, function: &Function<'a>) {
        if function.r#async || function.generator || function.this_param.is_some() {
            return;
        }
        if let Some(body) = &function.body {
            let body = self.text(body.span).to_string();
            self.read(name, start, callable, &function.params, body);
        }
    }

    fn value(&mut self, name: &str, start: u32, symbol: Option<SymbolId>, value: &Expression<'a>) {
        let callable = Callable::Function(symbol);
        match value {
            Expression::ArrowFunctionExpression(arrow) if !arrow.r#async => {
                let body = match &arrow.body {
                    ArrowFunctionBody::FunctionBody(body) => self.text(body.span).to_string(),
                    other => format!("({})", self.text(other.to_expression().span())),
                };
                self.read(name, start, &callable, &arrow.params, body);
            }
            Expression::FunctionExpression(function) => self.function(name, start, &callable, function),
            _ => {}
        }
    }
}

impl<'a> Visit<'a> for Reader<'_, 'a> {
    fn visit_export_declaration(&mut self, export: &ExportDeclaration<'a>) {
        let outer = std::mem::replace(&mut self.exported, true);
        walk::walk_export_declaration(self, export);
        self.exported = outer;
    }

    fn visit_export_default_declaration(&mut self, export: &ExportDefaultDeclaration<'a>) {
        let outer = std::mem::replace(&mut self.exported, true);
        walk::walk_export_default_declaration(self, export);
        self.exported = outer;
    }

    fn visit_function(&mut self, function: &Function<'a>, flags: oxc_syntax::scope::ScopeFlags) {
        if let Some(id) = function.id.as_ref().filter(|_| function.is_declaration()) {
            let callable = Callable::Function(id.symbol_id.get());
            self.function(id.name.as_str(), id.span.start, &callable, function);
        }
        let outer = std::mem::replace(&mut self.exported, false);
        walk::walk_function(self, function, flags);
        self.exported = outer;
    }

    fn visit_arrow_function_expression(&mut self, arrow: &ArrowFunctionExpression<'a>) {
        let outer = std::mem::replace(&mut self.exported, false);
        walk::walk_arrow_function_expression(self, arrow);
        self.exported = outer;
    }

    fn visit_variable_declarator(&mut self, declarator: &VariableDeclarator<'a>) {
        if let (Some(id), Some(value)) = (declarator.id.get_binding_identifier(), &declarator.init) {
            let symbol = id.symbol_id.get().filter(|symbol| self.sizes.fixed(*symbol));
            if symbol.is_some() {
                self.value(id.name.as_str(), id.span.start, symbol, value);
            }
        }
        walk::walk_variable_declarator(self, declarator);
    }

    fn visit_method_definition(&mut self, method: &MethodDefinition<'a>) {
        let hidden = method.accessibility == Some(TSAccessibility::Private)
            || matches!(method.key, PropertyKey::PrivateIdentifier(_));
        let plain = method.kind == MethodDefinitionKind::Method && method.decorators.is_empty() && !method.computed;
        if hidden && plain {
            let span = method.key.span();
            let name = self.text(span).to_string();
            self.function(&name, span.start, &Callable::Method(&name), &method.value);
        }
        walk::walk_method_definition(self, method);
    }
}

pub fn read(path: &str, source: &str, place: &dyn Fn(u32) -> (usize, usize), copies: &mut Vec<Copy>) {
    if !CATALOGUE.script.iter().any(|entry| entry.hinted(source)) {
        return;
    }
    crate::typescript::with_tokens(path, source, |file| {
        let semantic = SemanticBuilder::new()
            .with_build_nodes(true)
            .build(file.program)
            .semantic;
        let sizes = Sizes::of(&semantic, file.program);
        let mut reader = Reader {
            file,
            sizes,
            place,
            exported: false,
            copies,
        };
        reader.visit_program(file.program);
    });
}
