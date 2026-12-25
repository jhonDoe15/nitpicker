//! Where a value in a test comes from: whether it was just read from a store, or built in the test itself.
use super::super::stores::{STORE, declared_type, is_change};
use crate::engine::source::{SourceFile, named_children, walk};
use crate::java::fields::Fields;
use crate::java::helpers::enclosing_method;
use tree_sitter::Node;

const MAX_STEPS: usize = 20;

/// A read of rows through a store.
pub struct StoreRead<'t> {
    pub call: Node<'t>,
    /// The simple name of the store's type.
    pub store: String,
}

/// The value a local variable starts with.
fn initializer<'t>(file: &SourceFile, name: Node<'t>) -> Option<Node<'t>> {
    let method = enclosing_method(name)?;
    let mut found = Vec::new();
    walk(method, |node| {
        let own = node.kind() == "variable_declarator" && node.end_byte() <= name.start_byte();
        if own
            && node
                .field("name")
                .is_some_and(|own| file.text_of(own) == file.text_of(name))
        {
            found.extend(node.field("value"));
        }
        let written = node.kind() == "assignment_expression" && node.end_byte() <= name.start_byte();
        if written
            && node
                .field("left")
                .is_some_and(|left| file.text_of(left) == file.text_of(name))
        {
            found.extend(node.field("right"));
        }
    });
    found.pop()
}

/// The read of a store that a value comes from: `events.findById(1).getStatus()`, or through local variables.
pub fn store_read<'t>(file: &SourceFile, value: Node<'t>) -> Option<StoreRead<'t>> {
    let mut value = value;
    for _ in 0..MAX_STEPS {
        while value.kind() == "parenthesized_expression" {
            value = named_children(value).into_iter().next()?;
        }
        if value.kind() == "identifier" {
            value = initializer(file, value)?;
            continue;
        }
        let object = value.field("object").filter(|_| value.kind() == "method_invocation")?;
        let store = declared_type(file, object).filter(|kind| STORE.is_match(kind));
        let Some(store) = store else {
            value = object;
            continue;
        };
        let name = value.field("name").map(|name| file.text_of(name))?;
        return (!is_change(name)).then_some(StoreRead { call: value, store });
    }
    None
}
