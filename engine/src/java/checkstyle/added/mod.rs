//! The Checkstyle checks that nitpicker's own configuration does not hold and projects add most often, each as it runs
//! without properties. Written from Checkstyle's documentation and from what it reports.
mod booleans;
mod equals;
mod imports;
mod modifiers;
mod names;

use super::layout::Layout;
use super::report::Report;
use super::tree::Tree;
use crate::engine::source::SourceFile;

pub fn check(file: &SourceFile, report: &mut Report) -> bool {
    let Some(tree) = Tree::of(file) else { return false };
    let layout = Layout::of(file, &tree, &[]);
    layout.added_imports(report);
    for id in tree.ids() {
        layout.redundant_modifiers(id, report);
        match tree.kind(id) {
            "EMPTY_STAT" => layout.report_token(id, "coding.EmptyStatementCheck", "Empty statement.", report),
            "OBJBLOCK" => layout.equals_without_hash_code(id, report),
            "LITERAL_IF" => layout.boolean_return(id, report),
            _ => {
                layout.boolean_expression(id, report);
                layout.local_final_name(id, report);
            }
        }
    }
    true
}
