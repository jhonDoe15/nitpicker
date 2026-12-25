pub mod built;
mod limits;
pub mod names;
pub mod shapes;
pub mod zeros;

use crate::typescript::ParsedFile;
use crate::typescript::resolve::{Modules, with_side_parsed};
use crate::typescript::support::nodes::Nodes;
use oxc_ast::AstKind;
use oxc_ast::ast::{Argument, ExportDefaultDeclarationKind, Expression, Program, Statement};
use shapes::{Decl, Shape, Shapes, Type};
use std::cell::LazyCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

pub type Lazy<'n> = LazyCell<Fields, Box<dyn FnOnce() -> Fields + 'n>>;

#[derive(Default)]
pub struct Fields {
    pub shapes: Shapes,
    models: HashMap<String, Shape>,
    followed: HashSet<PathBuf>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Empty {
    Zero,
    False,
    Text,
}

impl Empty {
    pub fn said(self) -> &'static str {
        match self {
            Empty::Zero => "`0`",
            Empty::False => "`false`",
            Empty::Text => "empty text",
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Use {
    Change,
    Refusal,
    Search,
}

fn default_model(shapes: &Shapes, program: &Program) -> Option<Shape> {
    program.body.iter().find_map(|statement| match statement {
        Statement::ExportDefaultDeclaration(export) => match &export.declaration {
            ExportDefaultDeclarationKind::CallExpression(call) => {
                let schema = call.arguments.get(1).and_then(Argument::as_expression)?;
                shapes::schema_shape(shapes, schema)
            }
            _ => None,
        },
        Statement::ExpressionStatement(found) => match &found.expression {
            Expression::AssignmentExpression(assignment) => shapes::model_shape(shapes, &assignment.right),
            _ => None,
        },
        _ => None,
    })
}

fn imports<'b>(program: &'b Program<'b>) -> Vec<(String, &'b str)> {
    let mut found = Vec::new();
    for statement in &program.body {
        match statement {
            Statement::ImportDeclaration(import) => {
                let Some(source) = import.source.value.as_str() else {
                    continue;
                };
                for specifier in import.specifiers.iter().flatten() {
                    found.push((specifier.local().name.to_string(), source));
                }
            }
            Statement::VariableDeclaration(variables) => {
                for declarator in &variables.declarations {
                    let name = declarator.id.get_binding_identifier();
                    let Some(Expression::CallExpression(call)) = declarator.init.as_ref() else {
                        continue;
                    };
                    let required = matches!(&call.callee, Expression::Identifier(called) if called.name == "require");
                    let source = call.arguments.first().and_then(Argument::as_expression);
                    if let (true, Some(name), Some(Expression::StringLiteral(source))) = (required, name, source)
                        && let Some(source) = source.value.as_str()
                    {
                        found.push((name.name.to_string(), source));
                    }
                }
            }
            _ => {}
        }
    }
    found
}

fn models_of(nodes: &Nodes, shapes: &Shapes, models: &mut HashMap<String, Shape>) {
    for node in nodes.semantic.nodes().iter() {
        if let AstKind::VariableDeclarator(declarator) = node.kind()
            && let Some(name) = declarator.id.get_binding_identifier()
            && let Some(init) = declarator.init.as_ref()
            && let Some(shape) = shapes::model_shape(shapes, init)
        {
            models.insert(name.name.to_string(), shape);
        }
    }
}

impl Fields {
    pub fn of(nodes: &Nodes, parsed: &ParsedFile) -> Fields {
        let mut fields = Fields::default();
        fields.follow(parsed.program, parsed.path, 0);
        fields.shapes.read(nodes);
        models_of(nodes, &fields.shapes, &mut fields.models);
        fields
    }

    fn follow(&mut self, program: &Program, from: &str, depth: usize) {
        for (local, source) in imports(program) {
            let Some(file) = Modules::shared().followed(source, Path::new(from)) else {
                continue;
            };
            if depth > 0 && !self.followed.insert(file.clone()) {
                continue;
            }
            let Ok(text) = crate::engine::encoding::read_typescript(&file) else {
                continue;
            };
            let path = file.to_string_lossy().into_owned();
            with_side_parsed(&path, &text, |side| {
                let mut read = Shapes::default();
                let side_nodes = Nodes::of(side.program);
                read.read(&side_nodes);
                if let Some(shape) = default_model(&read, side.program) {
                    self.models.insert(local.clone(), shape);
                }
                models_of(&side_nodes, &read, &mut self.models);
                if read.is_built() && depth < 2 {
                    self.follow(side.program, &path, depth + 1);
                }
                self.shapes.named.extend(read.named);
                self.shapes.aliases.extend(read.aliases);
                self.shapes.bases.extend(read.bases);
            });
        }
    }

    pub fn shape(&self, name: &str) -> Option<Shape> {
        self.shapes.whole(name)
    }

    pub fn model(&self, name: &str) -> Option<&Shape> {
        self.models.get(name)
    }
}

pub fn empty(name: &str, declared: &[Decl], usage: Use, shown: impl Fn() -> bool) -> Option<Empty> {
    let kind = declared.iter().find_map(|decl| decl.kind);
    let allows = declared.iter().any(|decl| decl.allows_zero);
    let refuses_zero = declared.iter().any(|decl| decl.refuses_zero);
    let refuses_empty = declared.iter().any(|decl| decl.refuses_empty);
    let flag = kind == Some(Type::Flag) || kind.is_none() && names::is_flag(name);
    if flag {
        let consent = usage == Use::Refusal && names::is_consent(name);
        return (!consent).then_some(Empty::False);
    }
    if names::is_text(name) && matches!(kind, None | Some(Type::Text)) {
        return (usage == Use::Change && !refuses_empty).then_some(Empty::Text);
    }
    if refuses_zero || !matches!(kind, None | Some(Type::Number)) {
        return None;
    }
    let numeric = match usage {
        _ if allows => true,
        Use::Refusal => names::is_required_amount(name),
        _ if names::is_never_zero(name) => false,
        _ if names::is_amount(name) => true,
        _ => kind.is_some() && (declared.iter().any(|decl| decl.shows_zero) || shown()),
    };
    (numeric && !(usage == Use::Refusal && names::is_place(name) && !allows)).then_some(Empty::Zero)
}
