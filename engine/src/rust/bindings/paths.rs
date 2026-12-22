//! The paths a node names, as the crate model resolves them: through `use` items, aliases, globs, preludes and
//! `pub use` across the workspace. What the model cannot place stays as written.
use crate::rust::rules::crates::resolved;
use crate::rust::rules::support::View;

const TYPE_PATHS: &[&str] = &["type_identifier", "scoped_type_identifier"];

/// The text of a path or type with every path in it resolved.
pub fn written_path(view: &View, node: u32) -> String {
    if let Some(path) = resolved(view, node) {
        return path;
    }
    let mut text = String::new();
    let mut copied = view.nodes[node as usize].start;
    for inner in view.below(node).filter(|inner| TYPE_PATHS.contains(&view.kind(*inner))) {
        let at = &view.nodes[inner as usize];
        if at.start < copied {
            continue;
        }
        let Some(between) = view.file.text.get(copied..at.start) else { continue };
        text.push_str(between);
        text.push_str(&resolved(view, inner).unwrap_or_else(|| view.text(inner).to_string()));
        copied = at.end;
    }
    text.push_str(view.file.text.get(copied..view.nodes[node as usize].end).unwrap_or_default());
    text.trim().to_string()
}
