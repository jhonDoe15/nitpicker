//! Columns of a hand-written jOOQ table: UPPER_CASE instance `TableField`s, the form jOOQ's own generated tables use,
//! where each alias of a table is an instance. Checkstyle reports them; nitpicker does not.
use crate::engine::source::{SourceFile, Up, children, named_children};
use tree_sitter::Node;

const TABLES: &[&str] = &["TableImpl", "CustomTable"];

fn simple<'f>(file: &'f SourceFile, written: Node) -> &'f str {
    let bare = if written.kind() == "generic_type" {
        named_children(written).into_iter().next().unwrap_or(written)
    } else {
        written
    };
    file.text_of(bare).rsplit('.').next().unwrap_or_default().trim()
}

/// Whether the file names jOOQ's package: in an import, or where it writes the table's superclass out in full.
fn names_jooq(file: &SourceFile, parent: Node) -> bool {
    let imported = |part: Node| {
        file.text_of(part)
            .split_whitespace()
            .any(|word| word.starts_with("org.jooq."))
    };
    children(file.tree.root_node())
        .into_iter()
        .any(|part| part.kind() == "import_declaration" && imported(part))
        || file.text_of(parent).starts_with("org.jooq.")
}

fn upper_case(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_uppercase())
        && name
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

pub fn column(file: &SourceFile, field: Node, name: &str) -> bool {
    let typed = field
        .child_by_field_name("type")
        .is_some_and(|written| written.kind() != "array_type" && simple(file, written) == "TableField");
    let superclass = field
        .up()
        .and_then(|body| body.up())
        .filter(|class| class.kind() == "class_declaration")
        .and_then(|class| class.child_by_field_name("superclass"))
        .and_then(|clause| named_children(clause).into_iter().next());
    typed
        && upper_case(name)
        && superclass.is_some_and(|parent| TABLES.contains(&simple(file, parent)) && names_jooq(file, parent))
}
