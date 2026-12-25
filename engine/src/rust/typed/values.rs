use super::declared::{generic, held};
use super::scopes::{Scopes, Source};
use super::{Held, Project};
use crate::engine::source::{SourceFile, ancestor, named_children, walk};
use crate::rust::crates::Model;
use tree_sitter::Node;

const OPENS: &[&str] = &["unwrap", "expect", "unwrap_or_default"];
const KEEPS: &[&str] = &[
    "as_ref",
    "as_mut",
    "as_deref",
    "as_deref_mut",
    "clone",
    "cloned",
    "copied",
    "borrow",
    "to_owned",
];
const STEPS: usize = 64;

pub struct Values<'r, 'f> {
    pub file: &'f SourceFile,
    pub model: &'r Model<'f>,
    pub project: &'r Project,
    scopes: Scopes<'f>,
}

fn open(held: Held) -> Option<Held> {
    held.wraps.checked_sub(1).map(|wraps| Held { wraps, ..held })
}

pub fn first(node: Node) -> Option<Node> {
    let extra = |kind: &str| kind.ends_with("comment") || kind == "mutable_specifier";
    named_children(node).into_iter().find(|child| !extra(child.kind()))
}

impl<'r, 'f> Values<'r, 'f> {
    pub fn new(file: &'f SourceFile, model: &'r Model<'f>, project: &'r Project) -> Self {
        Values {
            file,
            model,
            project,
            scopes: Scopes::default(),
        }
    }

    pub fn of(&self, node: Node<'f>) -> Option<Held> {
        self.read(node, STEPS)
    }

    pub fn own(&self, node: Node<'f>) -> Option<Held> {
        let holder = ancestor(node, &["impl_item", "trait_item"])?;
        self.typed(holder.child_by_field_name("type")?)
    }

    fn typed(&self, node: Node<'f>) -> Option<Held> {
        let mut local = false;
        walk(node, |leaf| {
            let named = matches!(leaf.kind(), "type_identifier" | "identifier");
            local |= named && self.scopes.local(self.file, leaf, self.file.text_of(leaf));
        });
        if local { None } else { held(self.file, self.model, node) }
    }

    fn declared_nearby(&self, node: Node<'f>) -> bool {
        let first = self.file.text_of(node).split("::").next().unwrap_or_default().trim();
        generic(self.file, node, first) || self.scopes.local(self.file, node, first)
    }

    pub fn path(&self, node: Node<'f>) -> Option<String> {
        if self.declared_nearby(node) {
            None
        } else {
            self.model.resolve(node)
        }
    }

    pub fn kind(&self, node: Node<'f>) -> Option<String> {
        if self.declared_nearby(node) {
            None
        } else {
            self.model.resolve_type(node, self.file.text_of(node))
        }
    }

    fn read(&self, node: Node<'f>, steps: usize) -> Option<Held> {
        let steps = steps.checked_sub(1)?;
        match node.kind() {
            "self" => self.own(node),
            "identifier" => self.named(node, steps),
            "field_expression" => {
                let owner = self.read(node.child_by_field_name("value")?, steps)?;
                self.field(&owner, self.file.text_of(node.child_by_field_name("field")?))
            }
            "call_expression" => self.called(node, steps),
            "reference_expression" => self.read(node.child_by_field_name("value")?, steps),
            "try_expression" => open(self.read(first(node)?, steps)?),
            "parenthesized_expression" | "await_expression" => self.read(first(node)?, steps),
            "unary_expression" if self.file.text_of(node).starts_with('*') => self
                .read(first(node)?, steps)
                .filter(|held| !self.project.reads_through(held)),
            "struct_expression" => self.typed(node.child_by_field_name("name")?),
            _ => None,
        }
    }

    fn field(&self, owner: &Held, name: &str) -> Option<Held> {
        let shape = self.project.shapes.get(&owner.id).filter(|_| owner.wraps == 0)?;
        shape.fields.get(name).cloned()
    }

    fn named(&self, node: Node<'f>, steps: usize) -> Option<Held> {
        let found = self.scopes.binding(self.file, node, self.file.text_of(node))?;
        let known = match found.source {
            Source::Typed(kind) => self.typed(kind),
            Source::Valued(value) => self.read(value, steps),
            Source::Unknown => None,
        };
        (0..found.opened).try_fold(known?, |held, _| open(held))
    }

    fn called(&self, node: Node<'f>, steps: usize) -> Option<Held> {
        let mut function = node.child_by_field_name("function")?;
        if function.kind() == "generic_function" {
            function = function.child_by_field_name("function")?;
        }
        match function.kind() {
            "field_expression" => {
                let owner = self.read(function.child_by_field_name("value")?, steps)?;
                let name = self.file.text_of(function.child_by_field_name("field")?);
                match self.project.method(&owner.id, name).filter(|_| owner.wraps == 0) {
                    Some(method) => method.returns.clone(),
                    None if owner.wraps == 0 && self.project.declares(&owner.id, name) => None,
                    None if OPENS.contains(&name) => open(owner),
                    None if KEEPS.contains(&name) => Some(owner),
                    None => None,
                }
            }
            "scoped_identifier" => self.associated(function).or_else(|| self.function(function)),
            "identifier" => self.function(function),
            _ => None,
        }
    }

    fn associated(&self, function: Node<'f>) -> Option<Held> {
        let holder = function.child_by_field_name("path")?;
        let name = self.file.text_of(function.child_by_field_name("name")?);
        let owner = match self.file.text_of(holder) {
            "Self" => self.own(function)?.id,
            _ => self.kind(holder)?,
        };
        self.project.method(&owner, name)?.returns.clone()
    }

    fn function(&self, function: Node<'f>) -> Option<Held> {
        self.project.returns(&self.path(function)?)
    }
}
