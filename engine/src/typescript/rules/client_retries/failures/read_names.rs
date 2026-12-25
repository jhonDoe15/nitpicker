//! The names a piece of code reads, and whether one of them carries the failure.
use crate::typescript::rules::client_retries::File;
use crate::typescript::rules::support::view::Node;

const MAX_STEPS: usize = 4;

fn is_key_only(name: Node) -> bool {
    let Some(parent) = name.parent().filter(|parent| !parent.flag("computed")) else {
        return false;
    };
    (parent.is("Property") && parent.node("key") == Some(name))
        || (parent.is("MemberExpression") && parent.node("property") == Some(name))
}

pub fn names_read_by<'v>(root: Node<'v>) -> impl Iterator<Item = Node<'v>> {
    root.descendants()
        .into_iter()
        .filter(|node| node.is("Identifier") && !is_key_only(*node))
}

fn given_values<'v>(file: &File<'_, '_, 'v>, name: Node<'v>) -> Vec<Node<'v>> {
    let Some(variable) = file.variable(name) else {
        return Vec::new();
    };
    let declared = file.scopes.defs(variable).into_iter().map(|definition| definition.node);
    let mut values: Vec<_> = declared
        .filter(|node| node.is("VariableDeclarator"))
        .filter_map(|node| node.node("init"))
        .collect();
    let written = file.scopes.references(variable).into_iter().filter_map(|reference| {
        let parent = reference
            .identifier
            .parent()
            .filter(|parent| parent.is("AssignmentExpression"))?;
        let assigned = parent
            .node("left")
            .is_some_and(|left| left.is("Identifier") && left.name() == name.name());
        if assigned { parent.node("right") } else { None }
    });
    values.extend(written);
    values
}

pub fn is_defined_in<'v>(file: &File<'_, '_, 'v>, node: Node<'v>, source: Node<'v>) -> bool {
    let variable = Some(node)
        .filter(|node| node.is("Identifier"))
        .and_then(|node| file.variable(node));
    variable.is_some_and(|variable| {
        file.scopes
            .defs(variable)
            .iter()
            .any(|found| source.contains(found.name))
    })
}

fn reads_within<'v>(file: &File<'_, '_, 'v>, root: Node<'v>, sources: &[Node<'v>], steps: usize) -> bool {
    steps < MAX_STEPS
        && names_read_by(root).any(|name| {
            sources.iter().any(|source| is_defined_in(file, name, *source))
                || given_values(file, name)
                    .into_iter()
                    .any(|value| reads_within(file, value, sources, steps + 1))
        })
}

pub fn reads_any<'v>(file: &File<'_, '_, 'v>, root: Node<'v>, sources: &[Node<'v>]) -> bool {
    reads_within(file, root, sources, 0)
}
