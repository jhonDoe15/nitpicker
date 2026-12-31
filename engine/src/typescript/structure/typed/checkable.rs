//! Whether the project has anything for the check of unused options and props, for a run whose compiler cannot say.
//! Without it the check has nothing to report, so it is not told as one that could not run.
use super::workspace::places::extension;
use crate::typescript::runner::Project;
use crate::typescript::structure::limits::refused::parsed;
use crate::typescript::typed::unused_api::is_checkable;
use crate::typescript::types::nodes::NodeTable;
use rayon::prelude::*;

/// Whether a source file declares a component with props or a function with options.
pub fn any(project: &Project, files: &[&str], react: bool) -> bool {
    let layout = &project.layout;
    let is_read = |file: &str| {
        let is_code = extension(file).contains("ts") || (layout.javascript && extension(file).contains("js"));
        is_code && layout.is_source_file(file) && !layout.is_excluded(file) && !layout.is_generated_path(file)
    };
    files.par_iter().filter(|file| is_read(file)).any(|file| {
        let text = project.text(file).unwrap_or_default();
        let tree = parsed(file, &text);
        let table = tsrs_api_codec::encode_source_file(tree.as_node().as_source_file())
            .map_err(|problem| problem.to_string())
            .and_then(|(bytes, _)| NodeTable::read(bytes));
        table.is_ok_and(|table| is_checkable(&table, file, react))
    })
}
