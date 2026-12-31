use super::Resolver;
use crate::engine::source::children;
use tree_sitter::Node;

pub(super) fn unbounded_parameters(declaration: Node) -> Vec<bool> {
    if declaration.has_error() {
        return Vec::new();
    }
    children(declaration)
        .into_iter()
        .filter(|child| child.kind() == "type_parameters")
        .flat_map(children)
        .filter(|child| child.kind() == "type_parameter")
        .map(|parameter| children(parameter).iter().all(|part| part.kind() != "type_bound"))
        .collect()
}

impl Resolver<'_> {
    pub(in crate::java::types) fn has_local_class_named(&self, name: &str) -> bool {
        let simple = name.rsplit('.').next().unwrap_or(name);
        self.scope.names.values().any(|known| {
            known
                .split('.')
                .any(|part| part.starts_with(|first: char| first.is_ascii_digit()))
                && known
                    .rsplit('.')
                    .next()
                    .is_some_and(|part| part.trim_start_matches(|first: char| first.is_ascii_digit()) == simple)
        })
    }
}
