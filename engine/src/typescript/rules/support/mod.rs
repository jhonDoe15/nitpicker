//! Views that make the oxc tree answer the questions the ESLint rules ask of an ESTree.
pub mod changed_uses;
pub mod code_path;
pub mod composition_root;
pub mod declared;
pub mod early_errors;
pub mod estree;
pub mod fixes;
pub mod follow;
pub mod globals;
pub mod nodes;
pub mod scope;
pub mod static_value;
pub mod view;

pub fn clipped_points(text: &str, length: usize) -> String {
    match text.char_indices().nth(length) {
        Some((end, _)) => format!("{}...", &text[..end]),
        None => text.to_string(),
    }
}
