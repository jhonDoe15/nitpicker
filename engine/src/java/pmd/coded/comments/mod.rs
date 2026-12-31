//! Ports of PMD's rules about comments: how long they are, what they say and which declarations carry one.
mod access;
mod lines;
mod list;
mod required;

pub use lines::without_markup;
pub use list::{Comment, Comments};

use super::Port;

pub fn port(class: &str) -> Option<Port> {
    Some(match class {
        "CommentSizeRule" => lines::comment_size,
        "CommentContentRule" => lines::comment_content,
        "CommentRequiredRule" => required::comment_required,
        "CommentDefaultAccessModifierRule" => access::comment_default_access_modifier,
        _ => return None,
    })
}
