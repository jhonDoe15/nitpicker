//! How the class that builds a wrapper can still be given another one.

use super::wrapper::{Wrapper, declarations};
use super::{accepted, provides};
use crate::engine::source::{SourceFile, children, parent, walk};
use crate::java::types::project::JavaProject;
use crate::java::types::scope::Resolver;
use tree_sitter::Node;

/// The name of the field's declared type, where the value is kept in one.
fn declared_type<'f>(file: &'f SourceFile, body: Node, value: Node) -> Option<&'f str> {
    let holder = parent(value)?;
    let field = match holder.kind() {
        "variable_declarator" => parent(holder)?,
        "assignment_expression" => {
            let written = file.text_of(holder.child_by_field_name("left")?);
            let written = written.strip_prefix("this.").unwrap_or(written);
            declarations(body, "field_declaration").into_iter().find(|field| {
                children(*field)
                    .iter()
                    .filter_map(|part| part.child_by_field_name("name"))
                    .any(|name| file.text_of(name) == written)
            })?
        }
        _ => return None,
    };
    let kind = file
        .text_of(field.child_by_field_name("type")?)
        .split('<')
        .next()?
        .rsplit('.')
        .next()?;
    (!matches!(kind, "Object" | "var")).then_some(kind)
}

/// Whether the class takes or hands out a value of the wrapper, its supertypes, the field's type or the client inside,
/// or passes the client to the wrapper after building it.
pub(super) fn replaceable(
    project: &JavaProject,
    resolver: &Resolver,
    body: Node,
    value: Node,
    wrapper: &Wrapper,
) -> bool {
    let file = resolver.file;
    let mut names: Vec<String> = project
        .index
        .lineage(&wrapper.class)
        .iter()
        .filter(|name| project.sources.contains_key(*name))
        .cloned()
        .collect();
    names.extend([wrapper.class.clone(), wrapper.client.to_string()]);
    names.extend(declared_type(file, body, value).map(str::to_string));
    if names
        .iter()
        .any(|name| accepted(file, body, name) || provides(file, body, name))
    {
        return true;
    }
    calls_setter(resolver, body, wrapper, &names)
}

/// Whether the class calls a setter of the wrapper on a value of one of the types.
fn calls_setter(resolver: &Resolver, body: Node, wrapper: &Wrapper, names: &[String]) -> bool {
    let mut set_later = false;
    walk(body, |node| {
        if node.kind() != "method_invocation" {
            return;
        }
        let parts = node.child_by_field_name("object").zip(node.child_by_field_name("name"));
        set_later |= parts.is_some_and(|(object, name)| {
            wrapper.setters.contains(resolver.file.text_of(name))
                && resolver
                    .type_of(object)
                    .is_some_and(|kind| names.contains(&kind.name()))
        });
    });
    set_later
}
