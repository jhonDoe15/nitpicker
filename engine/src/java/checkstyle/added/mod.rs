//! The Checkstyle checks that nitpicker's own configuration does not hold and projects add most often, with the
//! properties a project gives them. Written from Checkstyle's documentation and from what it reports.
mod checks;
mod javadoc;
mod module;
mod regexp;

use super::answered;
use super::layout::Layout;
use super::report::Report;
use super::tree::Tree;
use crate::engine::FileRule;
use crate::engine::finding::Finding;
use crate::engine::request::Request;
use crate::engine::source::SourceFile;
use checks::Check;
use module::Module;

const RULE: &str = "CheckstyleAdded";
const MODULES_FLAG: &str = "--checkstyle-modules";
/// What runs without a list of modules.
const WITHOUT_PROPERTIES: [&str; 8] = [
    "EmptyStatement",
    "EqualsHashCode",
    "IllegalImport",
    "LocalFinalVariableName",
    "RedundantImport",
    "RedundantModifier",
    "SimplifyBooleanExpression",
    "SimplifyBooleanReturn",
];

/// The checks projects add to the configuration most often. `None` when the engine cannot read one of the modules the
/// way Checkstyle does: then every file goes to Checkstyle.
pub struct CheckstyleAdded(Option<Vec<Check>>);

impl Default for CheckstyleAdded {
    fn default() -> Self {
        CheckstyleAdded::of(WITHOUT_PROPERTIES.map(Module::named).into())
    }
}

impl CheckstyleAdded {
    fn of(modules: Vec<Module>) -> Self {
        CheckstyleAdded(modules.into_iter().map(Check::of).collect())
    }

    /// The modules of the request's list, when it has one.
    pub fn listed(request: &Request) -> Option<CheckstyleAdded> {
        let path = request.text(MODULES_FLAG)?;
        let text = std::fs::read_to_string(path).map_err(|error| error.to_string());
        let modules = text.and_then(|text| serde_json::from_str(&text).map_err(|error| error.to_string()));
        Some(modules.map_or_else(
            |problem| {
                eprintln!("{MODULES_FLAG} {path}: {problem}");
                CheckstyleAdded(None)
            },
            CheckstyleAdded::of,
        ))
    }
}

impl FileRule for CheckstyleAdded {
    fn id(&self) -> &'static str {
        RULE
    }
    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        out.append(&mut answered(file, |report| {
            self.0.as_ref().is_some_and(|checks| run(file, checks, report))
        }));
    }
}

fn run(file: &SourceFile, checks: &[Check], report: &mut Report) -> bool {
    let Some(tree) = Tree::of(file) else { return false };
    let layout = Layout::of(file, &tree, &[]);
    checks.iter().all(|check| check.run(file, &layout, report))
}
