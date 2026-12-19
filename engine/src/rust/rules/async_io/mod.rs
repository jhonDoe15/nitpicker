mod select;
#[cfg(test)]
mod select_tests;
pub use select::CancelledIo;
mod writer;
#[cfg(test)]
mod tests;

pub use writer::UnflushedWriter;

use super::support::View;
use crate::rust::crates::Model;

fn path<'f>(view: &View<'f>, model: &Model<'f>, node: u32) -> Option<String> {
    let span = &view.nodes[node as usize];
    let root = view.file.tree.root_node();
    let original = root.named_descendant_for_byte_range(span.start, span.end)?;
    if original.byte_range() != (span.start..span.end) {
        return None;
    }
    model.resolve(original)
}
