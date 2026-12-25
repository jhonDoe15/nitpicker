use super::words::{Meaning, Reader, Word, rendered};
use crate::engine::source::parent;
use crate::near::units::{Conversion, Named};
use tree_sitter::Node;

const FROM_ITS_ARGUMENT: &[&str] = &["From", "TryFrom"];
const INTO_ITS_ARGUMENT: &[&str] = &["Into", "TryInto"];
const PRIMITIVE: &str = "primitive_type";

struct Read<'t> {
    node: Node<'t>,
    words: Vec<Word>,
}

impl Read<'_> {
    fn declared_elsewhere(&self, reader: &Reader) -> bool {
        let head = self.words.iter().find(|word| word.meaning != Meaning::Raw);
        match head.map(|word| &word.meaning) {
            Some(Meaning::Item { id, .. }) => !reader.sites.borrow().contains_key(id),
            _ => self.node.kind() == PRIMITIVE,
        }
    }

    fn named(&self) -> Named {
        let spelled = self
            .words
            .iter()
            .map(|word| word.spelled.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        Named {
            value: spelled,
            item: Some(rendered(&self.words)),
        }
    }
}

pub fn conversion<'f>(reader: &Reader<'f>, function: Node<'f>) -> Option<Conversion> {
    let holder = parent(parent(function)?).filter(|holder| holder.kind() == "impl_item")?;
    let implemented = holder
        .child_by_field_name("trait")
        .filter(|found| found.kind() == "generic_type")?;
    let name = reader
        .file
        .text_of(implemented.child_by_field_name("type")?)
        .rsplit("::")
        .next()?;
    let list = implemented.child_by_field_name("type_arguments")?;
    let read = |node: Node<'f>| Read {
        node,
        words: reader.words(node, &|_, _| false),
    };
    let argument = read(crate::engine::source::named_children(list).into_iter().next()?);
    let itself = read(holder.child_by_field_name("type")?);
    let (from, to) = match name {
        name if FROM_ITS_ARGUMENT.contains(&name) => (argument, itself),
        name if INTO_ITS_ARGUMENT.contains(&name) => (itself, argument),
        _ => return None,
    };
    Some(Conversion {
        from: from.named(),
        to: to.named(),
        foreign: to.declared_elsewhere(reader),
    })
}
