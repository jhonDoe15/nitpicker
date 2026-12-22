//! The kind name of a Java node from a table by `kind_id`. `Node::kind` measures and validates the name on every call,
//! and nearly every Error Prone check asks each named node for it.
use std::sync::LazyLock;
use tree_sitter::{Language, Node};

static JAVA: LazyLock<Language> = LazyLock::new(|| tree_sitter_java::LANGUAGE.into());

static NAMES: LazyLock<Vec<&'static str>> = LazyLock::new(|| {
    let ids = (0..=u16::MAX).take(JAVA.node_kind_count());
    ids.map(|id| JAVA.node_kind_for_id(id).unwrap_or_default()).collect()
});

/// `tag` is `kind` for a node of a Java tree. The one id past the table is that of an `ERROR` node.
pub trait Tag {
    fn tag(&self) -> &'static str;
}

impl Tag for Node<'_> {
    #[inline]
    fn tag(&self) -> &'static str {
        let tag = NAMES.get(usize::from(self.kind_id())).copied().unwrap_or("ERROR");
        debug_assert_eq!(tag, self.kind(), "tag is for Java nodes");
        tag
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::source::walk;

    #[test]
    fn every_node_has_the_tag_of_its_kind() {
        let fixtures = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/errorprone");
        let paths = crate::engine::runner::collect_files(&[fixtures], &crate::java::Java);
        let mut texts: Vec<String> = paths.iter().filter_map(|path| std::fs::read_to_string(path).ok()).collect();
        texts.push("class A { void f( { = ) } ) @@ class".into());
        let mut parser = tree_sitter::Parser::new();
        parser.set_language(&JAVA).expect("the Java grammar");
        let (mut seen, mut errors) = (0usize, 0usize);
        for text in &texts {
            let tree = parser.parse(text, None).expect("a tree");
            walk(tree.root_node(), |node| {
                assert_eq!(node.tag(), node.kind());
                seen += 1;
                errors += usize::from(node.is_error());
            });
        }
        assert!(seen > 10_000 && errors > 0, "{seen} nodes, {errors} errors");
    }
}
