//! Columns of a hand-written jOOQ table: UPPER_CASE instance `TableField`s, the form jOOQ's own generated tables use,
//! where each alias of a table is an instance. Checkstyle reports them; nitpicker does not.
use crate::engine::source::{SourceFile, Up, children, named_children};
use crate::java::helpers::declarators;
use tree_sitter::Node;

const TABLES: &[&str] = &["TableImpl", "CustomTable"];

fn simple<'f>(file: &'f SourceFile, written: Node) -> &'f str {
    let bare = if written.kind() == "generic_type" { named_children(written).into_iter().next().unwrap_or(written) } else { written };
    file.text_of(bare).rsplit('.').next().unwrap_or_default().trim()
}

fn imports_jooq(file: &SourceFile) -> bool {
    children(file.tree.root_node()).into_iter().any(|part| part.kind() == "import_declaration" && file.text_of(part).contains("org.jooq."))
}

fn upper_case(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_uppercase()) && name.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

pub fn column(file: &SourceFile, field: Node) -> bool {
    let named = field.child_by_field_name("type").is_some_and(|written| simple(file, written) == "TableField");
    let table = field
        .up()
        .and_then(|body| body.up())
        .filter(|class| class.kind() == "class_declaration")
        .and_then(|class| class.child_by_field_name("superclass"))
        .and_then(|clause| named_children(clause).into_iter().next())
        .is_some_and(|parent| TABLES.contains(&simple(file, parent)));
    named && table && imports_jooq(file) && declarators(field).iter().all(|declarator| declarator.child_by_field_name("name").is_some_and(|name| upper_case(file.text_of(name))))
}
