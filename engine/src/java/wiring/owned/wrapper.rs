//! The project's own classes around a client (#6110): a class that keeps a client it builds itself, directly or
//! through another such class, gives its users no more say than the client does.

use super::{CLIENTS, LOMBOK_SETTING, annotated, built, fresh, takes_client};
use crate::engine::runner::parse_in;
use crate::engine::source::{SourceFile, children, walk};
use crate::java::helpers::has_modifier;
use crate::java::types::expr::{Receiver, unwrap};
use crate::java::types::project::JavaProject;
use crate::java::types::scope::{FileScope, Resolver, declared_name};
use std::collections::HashSet;
use std::path::PathBuf;
use tree_sitter::Node;

const DEEPEST: usize = 8;

/// The project class that a value builds, the client that class cannot be given, and its methods that take one later.
pub(super) struct Wrapper {
    pub class: String,
    pub client: &'static str,
    pub setters: HashSet<String>,
}

/// The wrapper that `value` builds with `new`, a static factory method or a builder of the project.
pub(super) fn of(project: &JavaProject, resolver: &Resolver, value: Node) -> Option<Wrapper> {
    let mut search = Search {
        project,
        seen: HashSet::new(),
        setters: HashSet::new(),
    };
    let found = search.value(resolver, value)?;
    Some(Wrapper {
        class: found.0,
        client: found.1,
        setters: search.setters,
    })
}

pub(super) struct Search<'p> {
    pub(super) project: &'p JavaProject,
    seen: HashSet<(String, usize)>,
    pub(super) setters: HashSet<String>,
}

pub(super) struct Class<'a, 't> {
    pub(super) name: &'a str,
    pub(super) file: &'a SourceFile,
    pub(super) resolver: &'a Resolver<'a>,
    pub(super) body: Node<'t>,
}

pub(super) fn arguments(node: Node) -> Vec<Node> {
    node.child_by_field_name("arguments")
        .map(|list| list.named_children(&mut list.walk()).collect())
        .unwrap_or_default()
}

pub(super) fn declarations<'t>(body: Node<'t>, kind: &str) -> Vec<Node<'t>> {
    children(body)
        .into_iter()
        .filter(|member| member.kind() == kind)
        .collect()
}

pub(super) fn takes(member: Node, count: usize) -> bool {
    let declared: Vec<Node> = member
        .child_by_field_name("parameters")
        .map(|list| list.named_children(&mut list.walk()).collect())
        .unwrap_or_default();
    match declared.last() {
        Some(last) if last.kind() == "spread_parameter" => count + 1 >= declared.len(),
        _ => declared.len() == count,
    }
}

/// The methods of the class with the name that take `count` arguments: any of them may be the one called.
pub(super) fn overloads<'t>(file: &SourceFile, body: Node<'t>, name: &str, count: usize) -> Vec<Node<'t>> {
    declarations(body, "method_declaration")
        .into_iter()
        .filter(|method| {
            takes(*method, count)
                && method
                    .child_by_field_name("name")
                    .is_some_and(|found| file.text_of(found) == name)
        })
        .collect()
}

/// Whether the call hands over a client or a builder, or a lambda that could make one. A builder that passes itself
/// hands over nothing its own methods were not given.
fn handed(resolver: &Resolver, value: Node) -> bool {
    resolver.file.text_of(value).contains("->")
        || arguments(value)
            .into_iter()
            .filter(|argument| argument.kind() != "this")
            .any(|argument| {
                resolver
                    .type_of(argument)
                    .is_some_and(|kind| kind.name().ends_with("Builder") || CLIENTS.contains(&kind.name().as_str()))
            })
}

impl<'p> Search<'p> {
    /// The class that `value` builds and the client it cannot be given.
    pub(super) fn value(&mut self, resolver: &Resolver, value: Node) -> Option<(String, &'static str)> {
        let value = unwrap(value);
        if handed(resolver, value) {
            return None;
        }
        match value.kind() {
            "object_creation_expression" if fresh(resolver, value) => {
                let class = resolver.type_of(value)?.name();
                let client = self.class(&class, |search, found| search.builds(found, arguments(value).len()))?;
                Some((class, client))
            }
            "method_invocation" => {
                let object = value.child_by_field_name("object")?;
                let name = resolver.file.text_of(value.child_by_field_name("name")?).to_string();
                let count = arguments(value).len();
                if let Some(Receiver::Static(owner)) = resolver.receiver(object) {
                    return self.once(format!("{owner}.{name}"), count, |search| {
                        search.class(&owner, |search, found| search.made(found, &name, count, true))
                    });
                }
                self.from_builder(resolver, value)
            }
            _ => None,
        }
    }

    /// `X.builder()...build()` or `new X.Builder()...build()`, where no link of the chain takes a client.
    fn from_builder(&mut self, resolver: &Resolver, value: Node) -> Option<(String, &'static str)> {
        let mut links = Vec::new();
        let mut at = value;
        while at.kind() == "method_invocation" {
            let object = at.child_by_field_name("object")?;
            if matches!(resolver.receiver(object), Some(Receiver::Static(_))) {
                break;
            }
            links.push(at);
            at = unwrap(object);
        }
        if !matches!(at.kind(), "method_invocation" | "object_creation_expression") || handed(resolver, at) {
            return None;
        }
        let builder = resolver.type_of(at)?.name();
        let named: Vec<(String, usize)> = links
            .iter()
            .map(|link| {
                Some((
                    resolver.file.text_of(link.child_by_field_name("name")?).to_string(),
                    arguments(*link).len(),
                ))
            })
            .collect::<Option<_>>()?;
        if links.iter().any(|link| handed(resolver, *link)) {
            return None;
        }
        let (name, count) = named.first()?.clone();
        self.class(&builder, |search, found| {
            let takes_one = named.iter().any(|(name, count)| {
                overloads(found.file, found.body, name, *count)
                    .iter()
                    .any(|method| CLIENTS.iter().any(|client| takes_client(found.file, *method, client)))
            });
            if takes_one {
                None
            } else {
                search.made(found, &name, count, false)
            }
        })
    }

    /// Runs `ask` unless it is already being asked further out, or the chain is too long to follow.
    pub(super) fn once<T>(
        &mut self,
        name: String,
        count: usize,
        ask: impl FnOnce(&mut Self) -> Option<T>,
    ) -> Option<T> {
        let key = (name, count);
        if self.seen.len() >= DEEPEST || !self.seen.insert(key.clone()) {
            return None;
        }
        let found = ask(self);
        self.seen.remove(&key);
        found
    }

    /// Reads the source of a project class and asks `ask` about its declaration.
    pub(super) fn class<T>(&mut self, name: &str, ask: impl FnOnce(&mut Self, &Class) -> Option<T>) -> Option<T> {
        if CLIENTS.contains(&name) {
            return None;
        }
        let path = PathBuf::from(self.project.sources.get(name)?);
        let file = parse_in(&path, &crate::java::Java, self.project.encoding)?;
        let scope = FileScope::of(&file);
        let resolver = Resolver::new(&self.project.index, &file, &scope);
        let mut body = None;
        walk(file.tree.root_node(), |node| {
            if node.kind() == "class_declaration" && declared_name(&file, &scope, node).as_deref() == Some(name) {
                body = body.or(node
                    .child_by_field_name("body")
                    .filter(|_| !annotated(&file, node, LOMBOK_SETTING)));
            }
        });
        ask(
            self,
            &Class {
                name,
                file: &file,
                resolver: &resolver,
                body: body?,
            },
        )
    }

    /// The wrapper that every `return` of every overload of a factory or `build` method builds.
    fn made(&mut self, class: &Class, name: &str, count: usize, is_static: bool) -> Option<(String, &'static str)> {
        let methods = overloads(class.file, class.body, name, count);
        let mut returned = Vec::new();
        for method in methods
            .iter()
            .filter(|method| has_modifier(**method, "static") == is_static)
        {
            walk(*method, |node| {
                if node.kind() == "return_statement" {
                    returned.extend(node.named_child(0));
                }
            });
        }
        let found: Vec<Option<(String, &'static str)>> = returned
            .into_iter()
            .map(|value| self.value(class.resolver, value))
            .collect();
        found
            .iter()
            .all(Option::is_some)
            .then(|| found.into_iter().next().flatten())
            .flatten()
    }

    /// The client a kept value stands for.
    pub(super) fn kept(&mut self, class: &Class, value: Node) -> Option<&'static str> {
        if let Some(client) = built(class.file, class.resolver, value) {
            return Some(client);
        }
        let creation = unwrap(value);
        let name = class.resolver.type_of(creation)?.name();
        self.once(name, arguments(creation).len(), |search| {
            search.value(class.resolver, creation)
        })
        .map(|(_, client)| client)
    }
}
