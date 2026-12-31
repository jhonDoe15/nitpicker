//! One added check with the properties of its module.
mod booleans;
mod equals;
mod imports;
mod modifiers;
mod names;

use super::javadoc::{style::Style, types::TypeTags};
use super::module::{Message, Module, Unread};
use super::regexp::Regexp;
use crate::engine::source::SourceFile;
use crate::java::checkstyle::layout::{Layout, documentation};
use crate::java::checkstyle::report::Report;
use imports::Illegal;
use modifiers::Redundant;
use names::LocalNames;

const EMPTY_STATEMENT: Message = Message::new("empty.statement", "Empty statement.");

/// Finds what one module reports in a file; false when the engine cannot answer for the file.
type Run = Box<dyn Fn(&SourceFile, &Layout, &mut Report) -> bool + Send + Sync>;

pub struct Check(Run);

/// A check that answers for every file the tree shows.
fn always(find: impl Fn(&Layout, &mut Report) + Send + Sync + 'static) -> Run {
    Box::new(move |_, layout, report| {
        find(layout, report);
        true
    })
}

impl Check {
    pub fn run(&self, file: &SourceFile, layout: &Layout, report: &mut Report) -> bool {
        (self.0)(file, layout, report)
    }

    /// `None` for a module the engine cannot answer the way Checkstyle does.
    pub fn of(module: Module) -> Option<Check> {
        Check::read(module).ok().map(Check)
    }

    fn read(module: Module) -> Result<Run, Unread> {
        Ok(match module.name.as_str() {
            "EmptyStatement" => always(move |layout, report| layout.empty_statements(&module, report)),
            "EqualsHashCode" => always(move |layout, report| layout.equals_and_hash_codes(&module, report)),
            "SimplifyBooleanExpression" => always(move |layout, report| layout.boolean_expressions(&module, report)),
            "SimplifyBooleanReturn" => always(move |layout, report| layout.boolean_returns(&module, report)),
            "RedundantImport" => always(move |layout, report| layout.redundant_imports(&module, report)),
            "IllegalImport" => {
                let check = Illegal::of(module)?;
                always(move |layout, report| check.find(layout, report))
            }
            "RedundantModifier" => {
                let check = Redundant::of(module)?;
                always(move |layout, report| check.find(layout, report))
            }
            "LocalFinalVariableName" => {
                let check = LocalNames::of(module)?;
                always(move |layout, report| check.find(layout, report))
            }
            "UnusedImports" => Box::new(move |file, layout, report| unused_imports(&module, file, layout, report)),
            "Regexp" => {
                let check = Regexp::of(module)?;
                Box::new(move |file, _, report| check.find(file, report))
            }
            "JavadocType" => {
                let check = TypeTags::of(module)?;
                Box::new(move |_, layout, report| check.find(layout, report))
            }
            "JavadocStyle" => {
                let check = Style::of(module)?;
                Box::new(move |file, layout, report| check.find(file, layout, report))
            }
            _ => return Err(Unread),
        })
    }
}

fn unused_imports(module: &Module, file: &SourceFile, layout: &Layout, report: &mut Report) -> bool {
    let source = module.source("imports");
    let docs = match module.is_on("processJavadoc", true) {
        true => documentation(file, std::slice::from_ref(&source), report),
        false => Some(Vec::new()),
    };
    let Some(docs) = docs else { return false };
    let message = |path: &str| module.message(imports::UNUSED, &[path]);
    Layout::of(file, layout.tree, &docs).unused_imports(&source, message, report);
    true
}

impl Layout<'_, '_> {
    fn empty_statements(&self, module: &Module, report: &mut Report) {
        let source = module.source("coding");
        for id in self.tree.ids().filter(|id| self.tree.kind(*id) == "EMPTY_STAT") {
            self.report_from(id, &source, module.message(EMPTY_STATEMENT, &[]), report);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Check;
    use crate::java::checkstyle::added::module::Module;
    use serde_json::{Value, from_value, json};

    #[test]
    fn values_are_read_as_the_list_shared_with_the_configuration_says() {
        let cases = include_str!("../../../../../tests/rules/checkstyle-modules-readable.json");
        for case in serde_json::from_str::<Vec<Value>>(cases).expect("cases") {
            let property = case["property"].as_str().expect("property");
            let module = json!({ "name": case["module"], "properties": { property: case["value"] } });
            let module: Module = from_value(module).expect("module");
            assert_eq!(Check::of(module).is_some(), case["isReadable"] == true, "{case}");
        }
    }
}
