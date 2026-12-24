//! The project's own classes around a client (#6110): a class that keeps a client it builds itself, directly or
//! through another such class, gives its users no more say than the client does.

use super::{CLIENTS, LOMBOK_SETTING, annotated, assigned, built, conditional, fresh, own_fields, takes_client};
use crate::engine::runner::parse_in;
use crate::engine::source::{SourceFile, children, parent, walk};
use crate::java::helpers::has_modifier;
use crate::java::types::expr::{Receiver, unwrap};
use crate::java::types::project::JavaProject;
use crate::java::types::scope::{FileScope, Resolver, declared_name};
use std::collections::HashSet;
use std::path::PathBuf;
use tree_sitter::Node;

const DEEPEST: usize = 8;

/// The project class that a value builds, and the client that class cannot be given.
pub(super) struct Wrapper {
    pub class: String,
    pub client: &'static str,
}

/// The wrapper that `value` builds with `new` or through a static factory method of the project.
pub(super) fn of(project: &JavaProject, resolver: &Resolver, value: Node) -> Option<Wrapper> {
    Search { project, seen: HashSet::new() }.value(resolver, value)
}

struct Search<'p> {
    project: &'p JavaProject,
    seen: HashSet<(String, usize)>,
}

struct Class<'a, 't> {
    name: &'a str,
    file: &'a SourceFile,
    resolver: &'a Resolver<'a>,
    body: Node<'t>,
}

fn arguments(node: Node) -> Vec<Node> {
    node.child_by_field_name("arguments").map(|list| list.named_children(&mut list.walk()).collect()).unwrap_or_default()
}

/// Whether the call hands over a client or a builder, or a lambda that could make one.
fn handed(resolver: &Resolver, value: Node) -> bool {
    resolver.file.text_of(value).contains("->")
        || arguments(value).into_iter().any(|argument| {
            resolver.type_of(argument).is_some_and(|kind| kind.name().ends_with("Builder") || CLIENTS.contains(&kind.name().as_str()))
        })
}

fn declarations<'t>(body: Node<'t>, kind: &str) -> Vec<Node<'t>> {
    children(body).into_iter().filter(|member| member.kind() == kind).collect()
}

fn parameters(member: Node) -> Vec<Node> {
    member.child_by_field_name("parameters").map(|list| list.named_children(&mut list.walk()).collect()).unwrap_or_default()
}

fn takes(member: Node, count: usize) -> bool {
    let declared = parameters(member);
    match declared.last() {
        Some(last) if last.kind() == "spread_parameter" => count + 1 >= declared.len(),
        _ => declared.len() == count,
    }
}

impl<'p> Search<'p> {
    fn value(&mut self, resolver: &Resolver, value: Node) -> Option<Wrapper> {
        let value = unwrap(value);
        if handed(resolver, value) {
            return None;
        }
        match value.kind() {
            "object_creation_expression" if fresh(resolver, value) => {
                let class = resolver.type_of(value)?.name();
                let client = self.class(&class, |search, found| search.builds(found, arguments(value).len()))?;
                Some(Wrapper { class, client })
            }
            "method_invocation" => {
                let Some(Receiver::Static(owner)) = resolver.receiver(value.child_by_field_name("object")?) else { return None };
                let name = resolver.file.text_of(value.child_by_field_name("name")?).to_string();
                let count = arguments(value).len();
                self.once(format!("{owner}.{name}"), count, |search| search.class(&owner, |search, found| search.made(found, &name, count)))
            }
            _ => None,
        }
    }

    /// Runs `ask` unless it is already being asked further out, or the chain is too long to follow.
    fn once<T>(&mut self, name: String, count: usize, ask: impl FnOnce(&mut Self) -> Option<T>) -> Option<T> {
        let key = (name, count);
        if self.seen.len() >= DEEPEST || !self.seen.insert(key.clone()) {
            return None;
        }
        let found = ask(self);
        self.seen.remove(&key);
        found
    }

    /// Reads the source of a project class and asks `ask` about its declaration.
    fn class<T>(&mut self, name: &str, ask: impl FnOnce(&mut Self, &Class) -> Option<T>) -> Option<T> {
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
                body = body.or(node.child_by_field_name("body").filter(|_| !annotated(&file, node, LOMBOK_SETTING)));
            }
        });
        ask(self, &Class { name, file: &file, resolver: &resolver, body: body? })
    }

    /// The wrapper every `return` of a static factory method builds.
    fn made(&mut self, class: &Class, name: &str, count: usize) -> Option<Wrapper> {
        let method = declarations(class.body, "method_declaration").into_iter().find(|method| {
            has_modifier(*method, "static")
                && takes(*method, count)
                && method.child_by_field_name("name").is_some_and(|found| class.file.text_of(found) == name)
        })?;
        let mut returned = Vec::new();
        walk(method, |node| {
            if node.kind() == "return_statement" {
                returned.extend(node.named_child(0));
            }
        });
        let mut found = returned.into_iter().map(|value| self.value(class.resolver, value));
        let first = found.next()??;
        found.all(|next| next.is_some()).then_some(first)
    }

    /// The client that `new` with `count` arguments leaves in a field, with no way to pass it in.
    fn builds(&mut self, class: &Class, count: usize) -> Option<&'static str> {
        let fields = own_fields(class.file, class.body);
        let initial: Vec<Node> = declarations(class.body, "field_declaration")
            .into_iter()
            .flat_map(children)
            .filter(|part| part.child_by_field_name("name").is_some_and(|name| fields.contains(class.file.text_of(name))))
            .filter_map(|part| part.child_by_field_name("value"))
            .collect();
        let initial = initial.into_iter().find_map(|value| self.kept(class, value));
        let constructors = declarations(class.body, "constructor_declaration");
        if constructors.is_empty() {
            return initial.or_else(|| self.inherited(class, 0));
        }
        let found: Vec<Option<&'static str>> = constructors
            .into_iter()
            .filter(|constructor| takes(*constructor, count))
            .map(|constructor| {
                let own = initial.or_else(|| self.constructed(class, constructor, &fields, &mut HashSet::new()));
                let client = own.or_else(|| self.inherited(class, passed_up(constructor)?))?;
                (!takes_client(class.file, constructor, client)).then_some(client)
            })
            .collect();
        found.iter().all(Option::is_some).then(|| found.first().copied().flatten()).flatten()
    }

    /// The client the superclass of the project keeps when its constructor with `count` arguments runs.
    fn inherited(&mut self, class: &Class, count: usize) -> Option<&'static str> {
        let parent = self.project.index.get(class.name)?.superclass.clone()?;
        self.once(parent.clone(), count, |search| search.class(&parent, |search, found| search.builds(found, count)))
    }

    /// The client a constructor, or a helper it always calls, leaves in a field.
    fn constructed<'t>(&mut self, class: &Class<'_, 't>, member: Node<'t>, fields: &HashSet<&str>, followed: &mut HashSet<usize>) -> Option<&'static str> {
        if !followed.insert(member.id()) {
            return None;
        }
        let mut values = Vec::new();
        assigned(class.file, fields, member, &mut values);
        if let Some(client) = values.into_iter().find_map(|value| self.kept(class, value)) {
            return Some(client);
        }
        let mut calls = Vec::new();
        walk(member, |node| {
            let own = match node.kind() {
                "explicit_constructor_invocation" => node.child(0).is_some_and(|first| first.kind() == "this"),
                "method_invocation" => node.child_by_field_name("object").is_none_or(|object| object.kind() == "this"),
                _ => false,
            };
            if own && !conditional(node, member) && !deferred(node, member) {
                calls.push(node);
            }
        });
        for call in calls {
            let count = arguments(call).len();
            if call.kind() == "explicit_constructor_invocation" {
                if let Some(client) = arguments(call).into_iter().find_map(|argument| self.kept(class, argument)) {
                    return Some(client);
                }
            }
            let called = match call.child_by_field_name("name") {
                Some(name) => declarations(class.body, "method_declaration")
                    .into_iter()
                    .find(|method| takes(*method, count) && method.child_by_field_name("name").is_some_and(|found| class.file.text_of(found) == class.file.text_of(name))),
                None => declarations(class.body, "constructor_declaration").into_iter().find(|other| takes(*other, count)),
            };
            if let Some(client) = called.and_then(|called| self.constructed(class, called, fields, followed)) {
                return Some(client);
            }
        }
        None
    }

    /// The client a kept value stands for.
    fn kept(&mut self, class: &Class, value: Node) -> Option<&'static str> {
        if let Some(client) = built(class.file, class.resolver, value) {
            return Some(client);
        }
        let creation = unwrap(value);
        let name = class.resolver.type_of(creation)?.name();
        self.once(name, arguments(creation).len(), |search| search.value(class.resolver, creation)).map(|inner| inner.client)
    }
}

/// The number of arguments a constructor gives the superclass, or `None` when it starts with `this(...)`.
fn passed_up(constructor: Node) -> Option<usize> {
    let body = constructor.child_by_field_name("body")?;
    match declarations(body, "explicit_constructor_invocation").first() {
        Some(call) => (call.child(0).is_some_and(|first| first.kind() == "super")).then(|| arguments(*call).len()),
        None => Some(0),
    }
}

/// Whether the node sits in a lambda or an anonymous class, which runs later if at all.
fn deferred(node: Node, member: Node) -> bool {
    std::iter::successors(parent(node), |at| parent(*at))
        .take_while(|at| at.id() != member.id())
        .any(|at| matches!(at.kind(), "lambda_expression" | "class_body"))
}
