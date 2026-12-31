//! What the files of a project read, whatever row it is.
use crate::typescript::row_changes::models::World;
use crate::typescript::row_changes::project::Project;
use crate::typescript::row_changes::values::syntax::{argument, key, string};
use oxc_ast::AstKind;
use oxc_ast::ast::Expression;
use oxc_span::GetSpan;
use std::collections::{HashMap, HashSet};

/// What the project reads, whatever row it is.
pub struct Reading<'a> {
    by_file: HashMap<usize, HashSet<&'a str>>,
    /// Something of the whole NestJS app reads what handlers return.
    pub intercepted: bool,
}

impl<'a> Reading<'a> {
    pub fn of(project: &Project<'a>) -> Reading<'a> {
        let intercepted = project.files.iter().any(|file| {
            let text = file.parsed.text;
            text.contains("useGlobalInterceptors") || text.contains("APP_INTERCEPTOR")
        });
        Reading {
            by_file: HashMap::new(),
            intercepted,
        }
    }

    /// Whether a method, hook, virtual or transform in the files of a model reads this name.
    pub fn read_by_model(&mut self, project: &Project<'a>, world: &World, model: usize, name: &str) -> bool {
        world.shape(model).files.iter().any(|file| {
            self.by_file
                .entry(*file)
                .or_insert_with(|| reads(project, *file))
                .contains(name)
        })
    }
}

fn reads<'a>(project: &Project<'a>, file: usize) -> HashSet<&'a str> {
    let found = &project.files[file];
    let mut names = HashSet::new();
    for (id, kind) in found.all() {
        match kind {
            AstKind::StaticMemberExpression(member) => {
                let parent = found.nodes.semantic.nodes().parent_node(id).kind();
                let target = matches!(parent, AstKind::AssignmentExpression(made) if made.left.span() == member.span);
                if !target {
                    names.insert(member.property.name.as_str());
                }
            }
            AstKind::ComputedMemberExpression(member) => names.extend(string(&member.expression)),
            AstKind::CallExpression(call) => {
                let got = matches!(&call.callee, Expression::StaticMemberExpression(member)
                    if matches!(member.property.name.as_str(), "get" | "getDataValue"));
                if got {
                    names.extend(argument(&call.arguments, 0).and_then(string));
                }
            }
            AstKind::ObjectPattern(pattern) => {
                names.extend(pattern.properties.iter().filter_map(|property| key(&property.key)));
            }
            _ => {}
        }
    }
    names
}
