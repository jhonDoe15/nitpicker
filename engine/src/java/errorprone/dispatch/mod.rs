use crate::engine::nodes::java_kinds::Tag;
use tree_sitter::{Language, Node};

#[cfg(test)]
mod reach;
#[cfg(test)]
mod sources;
#[cfg(test)]
mod tests;

pub const ANY: &[&str] = &[];
pub const CALL: &[&str] = &["method_invocation"];
pub const METHOD: &[&str] = &["method_declaration"];
pub const BINARY: &[&str] = &["binary_expression"];
pub const CREATION: &[&str] = &["object_creation_expression"];

#[cfg(test)]
thread_local! {
    /// How many tables this thread built.
    pub static TABLES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub struct Dispatch {
    by_kind: Vec<Vec<usize>>,
    unknown: Vec<usize>,
}

impl Dispatch {
    pub fn of<'a>(kinds: impl Iterator<Item = &'a [&'a str]> + Clone) -> Dispatch {
        #[cfg(test)]
        TABLES.set(TABLES.get() + 1);
        let java: Language = tree_sitter_java::LANGUAGE.into();
        let reading = |kind: &str| -> Vec<usize> {
            let checks = kinds.clone().enumerate();
            checks
                .filter(|(_, read)| read.is_empty() || read.contains(&kind))
                .map(|(at, _)| at)
                .collect()
        };
        let ids = (0..=u16::MAX).take(java.node_kind_count());
        let by_kind = ids
            .map(|id| reading(java.node_kind_for_id(id).unwrap_or_default()))
            .collect();
        Dispatch {
            by_kind,
            unknown: reading("ERROR"),
        }
    }

    pub fn checks(&self, node: Node) -> &[usize] {
        debug_assert_eq!(node.tag(), node.kind());
        self.by_kind.get(usize::from(node.kind_id())).unwrap_or(&self.unknown)
    }
}
