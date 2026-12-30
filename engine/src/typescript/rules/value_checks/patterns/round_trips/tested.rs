//! Whether the tests named like the file (`store.test.ts` for `store.ts`) hold one test that runs both functions of a
//! pair. They nearly always do, and then the caller, who has to read every test of the project, is not asked.
use crate::typescript::lint_facts::{Project, project_at};
use crate::typescript::rules::Context;
use crate::typescript::{ParsedFile, with_parsed};
use oxc_ast::ast::{Argument, BindingIdentifier, CallExpression, Expression, IdentifierName, IdentifierReference};
use oxc_ast_visit::{Visit, walk};
use oxc_span::Span;
use std::path::Path;
use std::sync::Arc;

const TEST_CALLS: [&str; 3] = ["it", "test", "specify"];
const OUTPUT_FOLDERS: [&str; 6] = ["dist", "build", "generated", "coverage", "reports/quality", "target"];

/// `rootName`: the identifier that `it.each(rows)` or `it.only` starts with.
fn root_name<'b>(callee: &'b Expression) -> Option<&'b str> {
    let mut current = callee;
    loop {
        current = match current {
            Expression::Identifier(name) => return Some(name.name.as_str()),
            Expression::CallExpression(call) => &call.callee,
            Expression::StaticMemberExpression(member) => &member.object,
            Expression::TaggedTemplateExpression(tagged) => &tagged.tag,
            _ => return None,
        }
    }
}

/// Which of the two names stand in some nodes, as they are written there.
struct Named<'t> {
    text: &'t str,
    pair: [&'t str; 2],
    found: [bool; 2],
}

impl Named<'_> {
    fn meet(&mut self, span: Span) {
        let written = &self.text[span.start as usize..span.end as usize];
        for (name, found) in self.pair.iter().zip(&mut self.found) {
            *found |= *name == written;
        }
    }
}

impl<'a> Visit<'a> for Named<'_> {
    fn visit_identifier_reference(&mut self, it: &IdentifierReference<'a>) {
        self.meet(it.span);
    }

    fn visit_identifier_name(&mut self, it: &IdentifierName<'a>) {
        self.meet(it.span);
    }

    fn visit_binding_identifier(&mut self, it: &BindingIdentifier<'a>) {
        self.meet(it.span);
    }
}

struct Tests<'t> {
    text: &'t str,
    pair: [&'t str; 2],
    runs_both: bool,
}

impl Tests<'_> {
    fn has_both(&self, arguments: &[Argument]) -> bool {
        let mut named = Named {
            text: self.text,
            pair: self.pair,
            found: [false; 2],
        };
        for argument in arguments {
            named.visit_argument(argument);
        }
        named.found == [true; 2]
    }
}

impl<'a> Visit<'a> for Tests<'_> {
    fn visit_call_expression(&mut self, it: &CallExpression<'a>) {
        let is_test = root_name(&it.callee).is_some_and(|name| TEST_CALLS.contains(&name));
        self.runs_both |= is_test && self.has_both(it.arguments.get(1..).unwrap_or_default());
        if !self.runs_both {
            walk::walk_call_expression(self, it);
        }
    }
}

fn one_test_runs(file: &ParsedFile, pair: [&str; 2]) -> bool {
    let mut tests = Tests {
        text: file.text,
        pair,
        runs_both: false,
    };
    if file.has_tree && file.errors.is_empty() {
        tests.visit_program(file.program);
    }
    tests.runs_both
}

fn is_output(below: &str) -> bool {
    let mut folders = OUTPUT_FOLDERS.iter();
    folders.any(|folder| below.strip_prefix(folder).is_some_and(|rest| rest.starts_with('/')))
}

/// Whether the caller reads the file too when it looks for tests: a listed test outside hidden folders, build output
/// and repositories inside the project.
fn is_test_of(project: &Project, below: &str) -> bool {
    let hidden = below.split('/').any(|part| part.starts_with('.'));
    let folders = Path::new(below).ancestors().skip(1);
    !hidden
        && !is_output(below)
        && project.layout.is_test_file(below)
        && !project.layout.is_excluded(below)
        && !project.layout.is_generated_path(below)
        && folders
            .take_while(|folder| !folder.as_os_str().is_empty())
            .all(|folder| !project.root.join(folder).join(".git").exists())
}

/// The tests named like the file that is checked.
pub struct TestsBeside {
    project: Arc<Project>,
    /// The start of their names: the file's own up to its first dot.
    start: String,
}

impl TestsBeside {
    /// `None` when the caller did not describe the project in `root`.
    pub fn of(context: &Context, root: &str) -> Option<TestsBeside> {
        let project = project_at(context.setting("project")?).ok()?;
        (project.root == Path::new(root)).then(|| TestsBeside::in_project(project, context.display()))
    }

    pub fn in_project(project: Arc<Project>, file: &str) -> TestsBeside {
        let name = file.rsplit('/').next().unwrap_or(file);
        let start = format!("{}.", name.split('.').next().unwrap_or(name));
        TestsBeside { project, start }
    }

    pub fn run_both(&self, pair: [&str; 2]) -> bool {
        let mut tests = self.project.code_files().filter(|listed| {
            let name = listed.rsplit('/').next().unwrap_or(listed);
            name.starts_with(&self.start) && is_test_of(&self.project, &self.project.below_root(listed))
        });
        tests.any(|test| {
            std::fs::read_to_string(test).is_ok_and(|text| {
                pair.iter().all(|name| text.contains(name))
                    && with_parsed(test, &text, |file| one_test_runs(file, pair))
            })
        })
    }
}
