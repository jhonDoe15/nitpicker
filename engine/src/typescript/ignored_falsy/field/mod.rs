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
use std::sync::{Arc, Mutex, OnceLock};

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

fn imports(program: &Program) -> Vec<(String, String)> {
    let mut found = Vec::new();
    for statement in &program.body {
        match statement {
            Statement::ImportDeclaration(import) => {
                let Some(source) = import.source.value.as_str() else {
                    continue;
                };
                for specifier in import.specifiers.iter().flatten() {
                    found.push((specifier.local().name.to_string(), source.to_string()));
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
                        found.push((name.name.to_string(), source.to_string()));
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

/// What an imported file declares, read once a run however many files import it.
struct Imported {
    default: Option<Shape>,
    models: HashMap<String, Shape>,
    shapes: Shapes,
    imports: Vec<(String, String)>,
}

fn imported(file: &Path) -> Option<Arc<Imported>> {
    type Known = Mutex<HashMap<PathBuf, Option<Arc<Imported>>>>;
    static KNOWN: OnceLock<Known> = OnceLock::new();
    let known = KNOWN.get_or_init(Known::default);
    if let Some(found) = known.lock().expect("lock").get(file) {
        return found.clone();
    }
    let found = crate::engine::encoding::read_typescript(file).ok().and_then(|text| {
        with_side_parsed(&file.to_string_lossy(), &text, |side| {
            let mut shapes = Shapes::default();
            let nodes = Nodes::of(side.program);
            shapes.read(&nodes);
            let mut models = HashMap::new();
            models_of(&nodes, &shapes, &mut models);
            Arc::new(Imported {
                default: default_model(&shapes, side.program),
                models,
                imports: if shapes.is_built() {
                    imports(side.program)
                } else {
                    Vec::new()
                },
                shapes,
            })
        })
    });
    known.lock().expect("lock").insert(file.to_path_buf(), found.clone());
    found
}

impl Fields {
    pub fn of(nodes: &Nodes, parsed: &ParsedFile) -> Fields {
        let mut fields = Fields::default();
        fields.follow(&imports(parsed.program), Path::new(parsed.path), 0);
        fields.shapes.read(nodes);
        models_of(nodes, &fields.shapes, &mut fields.models);
        fields
    }

    fn follow(&mut self, imports: &[(String, String)], from: &Path, depth: usize) {
        for (local, source) in imports {
            let Some(file) = Modules::shared().followed(source, from) else {
                continue;
            };
            if depth > 0 && !self.followed.insert(file.clone()) {
                continue;
            }
            let Some(side) = imported(&file) else {
                continue;
            };
            if let Some(shape) = &side.default {
                self.models.insert(local.clone(), shape.clone());
            }
            self.models.extend(side.models.clone());
            if depth < 2 {
                self.follow(&side.imports, &file, depth + 1);
            }
            self.shapes.named.extend(side.shapes.named.clone());
            self.shapes.aliases.extend(side.shapes.aliases.clone());
            self.shapes.bases.extend(side.shapes.bases.clone());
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
