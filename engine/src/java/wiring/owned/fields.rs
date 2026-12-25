//! Which client a constructor of a wrapper leaves in a field that nothing from outside fills.

use super::wrapper::{Class, Search, arguments, declarations, overloads, takes};
use super::{CLIENTS, conditional, own_fields, shadowed, takes_client};
use crate::engine::source::{children, parent, walk};
use std::collections::{HashMap, HashSet};
use tree_sitter::Node;

/// The fields a run of code surely fills with a client it builds, and the fields it may fill with anything else.
#[derive(Default)]
struct Filled {
    built: HashMap<String, &'static str>,
    given: HashSet<String>,
}

impl Filled {
    fn add(&mut self, other: Filled) {
        self.built.extend(other.built);
        self.given.extend(other.given);
    }

    fn client(&self) -> Option<&'static str> {
        let mut left: Vec<(&String, &&'static str)> = self
            .built
            .iter()
            .filter(|(field, _)| !self.given.contains(*field))
            .collect();
        left.sort();
        left.first().map(|(_, client)| **client)
    }
}

impl<'p> Search<'p> {
    /// The client that `new` with `count` arguments leaves in a field, with no way to pass it in.
    pub(super) fn builds(&mut self, class: &Class, count: usize) -> Option<&'static str> {
        for method in declarations(class.body, "method_declaration") {
            if CLIENTS.iter().any(|client| takes_client(class.file, method, client)) {
                self.setters.extend(
                    method
                        .child_by_field_name("name")
                        .map(|name| class.file.text_of(name).to_string()),
                );
            }
        }
        let fields = own_fields(class.file, class.body);
        let constructors = declarations(class.body, "constructor_declaration");
        if constructors.is_empty() {
            return self
                .initial(class, &fields)
                .client()
                .or_else(|| self.inherited(class, 0));
        }
        let found: Vec<Option<&'static str>> = constructors
            .into_iter()
            .filter(|constructor| takes(*constructor, count))
            .map(|constructor| {
                let mut filled = self.initial(class, &fields);
                filled.add(self.run(class, constructor, &fields, &mut HashSet::new()));
                let client = filled
                    .client()
                    .or_else(|| self.inherited(class, passed_up(constructor)?))?;
                (!takes_client(class.file, constructor, client)).then_some(client)
            })
            .collect();
        found
            .iter()
            .all(Option::is_some)
            .then(|| found.first().copied().flatten())
            .flatten()
    }

    /// What field initializers and instance initializer blocks leave.
    fn initial<'t>(&mut self, class: &Class<'_, 't>, fields: &HashSet<&str>) -> Filled {
        let mut filled = Filled::default();
        for part in declarations(class.body, "field_declaration")
            .into_iter()
            .flat_map(children)
        {
            let (Some(name), Some(value)) = (part.child_by_field_name("name"), part.child_by_field_name("value"))
            else {
                continue;
            };
            let name = class.file.text_of(name);
            if let Some(client) = fields.contains(name).then(|| self.kept(class, value)).flatten() {
                filled.built.insert(name.to_string(), client);
            }
        }
        for block in declarations(class.body, "block") {
            filled.add(self.run(class, block, fields, &mut HashSet::new()));
        }
        filled
    }

    /// The client the superclass of the project keeps when its constructor with `count` arguments runs.
    fn inherited(&mut self, class: &Class, count: usize) -> Option<&'static str> {
        let parent = self.project.index.get(class.name)?.superclass.clone()?;
        self.once(parent.clone(), count, |search| {
            search.class(&parent, |search, found| search.builds(found, count))
        })
    }

    /// What a constructor or block, and the helpers it calls, leave in the fields.
    fn run<'t>(
        &mut self,
        class: &Class<'_, 't>,
        member: Node<'t>,
        fields: &HashSet<&str>,
        followed: &mut HashSet<usize>,
    ) -> Filled {
        let mut filled = Filled::default();
        if !followed.insert(member.id()) {
            return filled;
        }
        let (mut writes, mut calls) = (Vec::new(), Vec::new());
        walk(member, |node| match node.kind() {
            "assignment_expression" => writes.push(node),
            "explicit_constructor_invocation" if node.child(0).is_some_and(|first| first.kind() == "this") => {
                calls.push(node)
            }
            "method_invocation"
                if node
                    .child_by_field_name("object")
                    .is_none_or(|object| object.kind() == "this") =>
            {
                calls.push(node)
            }
            _ => {}
        });
        for write in writes {
            let (Some(left), Some(right)) = (write.child_by_field_name("left"), write.child_by_field_name("right"))
            else {
                continue;
            };
            let written = class.file.text_of(left);
            let name = written.strip_prefix("this.").unwrap_or(written);
            if !fields.contains(name) || shadowed(class.file, member, left) || right.kind() == "null_literal" {
                continue;
            }
            match self.kept(class, right) {
                Some(client) if sure(write, member) => {
                    filled.built.insert(name.to_string(), client);
                }
                Some(_) => {}
                None => {
                    filled.given.insert(name.to_string());
                }
            }
        }
        for call in calls {
            let mut after = self.called(class, call, fields, followed);
            if call.kind() == "explicit_constructor_invocation" {
                if let Some(client) = arguments(call)
                    .into_iter()
                    .find_map(|argument| self.kept(class, argument))
                {
                    after.built.extend(after.given.drain().map(|field| (field, client)));
                }
            }
            if !sure(call, member) {
                after.built.clear();
            }
            filled.add(after);
        }
        filled
    }

    /// What a `this(...)` or helper call leaves: built only where every overload it may mean builds it.
    fn called<'t>(
        &mut self,
        class: &Class<'_, 't>,
        call: Node<'t>,
        fields: &HashSet<&str>,
        followed: &mut HashSet<usize>,
    ) -> Filled {
        let count = arguments(call).len();
        let targets = match call.child_by_field_name("name") {
            Some(name) => overloads(class.file, class.body, class.file.text_of(name), count),
            None => declarations(class.body, "constructor_declaration")
                .into_iter()
                .filter(|other| takes(*other, count))
                .collect(),
        };
        let mut all: Option<Filled> = None;
        for target in targets {
            let next = self.run(class, target, fields, &mut followed.clone());
            match &mut all {
                None => all = Some(next),
                Some(found) => {
                    found.built.retain(|field, _| next.built.contains_key(field));
                    found.given.extend(next.given);
                }
            }
        }
        all.unwrap_or_default()
    }
}

/// Whether the node runs whenever the member does, and at least once.
fn sure(node: Node, member: Node) -> bool {
    !conditional(node, member)
        && !std::iter::successors(parent(node), |at| parent(*at))
            .take_while(|at| at.id() != member.id())
            .any(|at| {
                matches!(
                    at.kind(),
                    "lambda_expression"
                        | "class_body"
                        | "for_statement"
                        | "enhanced_for_statement"
                        | "while_statement"
                        | "do_statement"
                )
            })
}

/// The number of arguments a constructor gives the superclass, or `None` when it starts with `this(...)`.
fn passed_up(constructor: Node) -> Option<usize> {
    let body = constructor.child_by_field_name("body")?;
    match declarations(body, "explicit_constructor_invocation").first() {
        Some(call) => (call.child(0).is_some_and(|first| first.kind() == "super")).then(|| arguments(*call).len()),
        None => Some(0),
    }
}
