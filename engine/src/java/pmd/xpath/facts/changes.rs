//! `nitpicker:writtenOnlyAt` and `nitpicker:changedOnlyAt`: when the code of a file writes a field or changes the
//! collection it holds.
use super::units::{Unit, wanted};
use crate::java::context::Moment;
use crate::java::pmd::tree::ROOT;
use crate::java::pmd::xpath::eval::Machine;
use std::collections::BTreeSet;
use std::sync::Arc;

/// Calls on a collection or map that change it.
const MUTATORS: &[&str] = &[
    "add",
    "addAll",
    "put",
    "putAll",
    "putIfAbsent",
    "remove",
    "removeIf",
    "removeAll",
    "retainAll",
    "clear",
    "merge",
    "compute",
    "computeIfAbsent",
    "computeIfPresent",
    "replace",
    "replaceAll",
    "offer",
    "offerFirst",
    "offerLast",
    "push",
    "pop",
    "poll",
    "pollFirst",
    "pollLast",
    "addFirst",
    "addLast",
    "removeFirst",
    "removeLast",
    "set",
    "sort",
];

/// Calls on a collection or map that only read it and hand out nothing that could change it.
const READERS: &[&str] = &[
    "get",
    "getOrDefault",
    "contains",
    "containsKey",
    "containsValue",
    "containsAll",
    "isEmpty",
    "size",
    "stream",
    "forEach",
    "equals",
    "hashCode",
    "toString",
    "indexOf",
    "lastIndexOf",
    "peek",
    "peekFirst",
    "peekLast",
    "element",
    "first",
    "last",
    "getFirst",
    "getLast",
    "firstKey",
    "lastKey",
    "ceiling",
    "floor",
    "higher",
    "lower",
];

#[derive(Clone, Copy, PartialEq)]
pub enum Use {
    Read,
    Write,
    Change,
    Escape,
}

/// The code that may set a field up.
struct Setup {
    moments: BTreeSet<Moment>,
    is_static: bool,
}

impl Setup {
    fn allows(&self, unit: &Unit) -> bool {
        (self.is_static && unit.class_init)
            || (!(self.is_static && unit.per_instance)
                && unit.moments.iter().any(|moment| self.moments.contains(moment)))
    }
}

impl Machine<'_, '_> {
    /// The field a node names: a field declaration, or a variable name in one.
    pub fn field_of(&self, node: u32) -> Option<(u32, Arc<str>)> {
        let declaration = match self.name(node) {
            "FieldDeclaration" => node,
            "VariableId" => {
                let declaration = self.above(self.above(node)?)?;
                Some(declaration).filter(|declaration| self.name(*declaration) == "FieldDeclaration")?
            }
            _ => return None,
        };
        let declarators = self.kids_named(declaration, "VariableDeclarator");
        let [declarator] = declarators.as_slice() else {
            return None;
        };
        let id = self.kids_named(*declarator, "VariableId").first().copied()?;
        Some((declaration, self.text_of(id, "Name")?))
    }

    /// The variable names and field accesses in a class body that write this name.
    pub fn accesses<'s>(&'s self, body: u32, name: &'s str) -> impl Iterator<Item = u32> + 's {
        self.below(body).filter(move |access| {
            matches!(self.name(*access), "VariableAccess" | "FieldAccess")
                && self.text_of(*access, "Name").as_deref() == Some(name)
        })
    }

    /// Whether a unit declares a local, parameter or lambda parameter of the field's name, which hides the field there.
    pub fn hides(&self, unit: u32, name: &str) -> bool {
        self.below(unit).any(|node| {
            self.name(node) == "VariableId" && self.text_of(node, "Name").as_deref() == Some(name) && {
                let declarator = self.parent(node);
                declarator == ROOT || self.name(self.parent(declarator)) != "FieldDeclaration"
            }
        })
    }

    /// What a use of the field does to it, from where it stands.
    pub fn use_of(&self, access: u32) -> Use {
        let up = self.parent(access);
        let first = |of: u32| self.tree.nodes[of as usize].children.first().copied();
        match self.name(up) {
            "AssignmentExpression" if first(up) == Some(access) => Use::Write,
            "UnaryExpression"
                if self
                    .text_of(up, "Operator")
                    .is_some_and(|operator| matches!(&*operator, "++" | "--")) =>
            {
                Use::Write
            }
            "MethodCall" if first(up) == Some(access) => match self.text_of(up, "MethodName") {
                Some(name) if MUTATORS.contains(&&*name) => Use::Change,
                Some(name) if READERS.contains(&&*name) => Use::Read,
                _ => Use::Escape,
            },
            "ForeachStatement" if self.tree.nodes[up as usize].children.get(1) == Some(&access) => Use::Read,
            _ => Use::Escape,
        }
    }

    /// `nitpicker:writtenOnlyAt` and `nitpicker:changedOnlyAt`: every write of a private field of the file (and, when
    /// `changes` is set, every call that changes the collection it holds) runs at one of the named moments, and the
    /// field is never handed out, viewed or read by another class. A write of the name through another receiver
    /// (`other.field = x`) or of a local that hides the field counts as a write at no known moment. Container injection
    /// and a static or instance initializer of the declaring class count as set-up.
    pub fn only_at(&self, node: u32, names: &[String], changes: bool) -> bool {
        let Some((declaration, name)) = self.field_of(node) else {
            return false;
        };
        let Some(body) = self.above(declaration) else {
            return false;
        };
        if self.text_of(declaration, "Visibility").as_deref() != Some("private") {
            return false;
        }
        let setup = Setup {
            moments: wanted(names),
            is_static: self.flag_of(declaration, "Static"),
        };
        self.accesses(body, &name).all(|access| match self.use_of(access) {
            Use::Read => true,
            Use::Change | Use::Escape if !changes => true,
            Use::Escape => false,
            Use::Write | Use::Change => self.at_setup(access, &setup),
        })
    }

    fn at_setup(&self, access: u32, setup: &Setup) -> bool {
        let receiver = self.tree.nodes[access as usize].children.first();
        let on_this = self.name(access) == "VariableAccess"
            || receiver.is_some_and(|receiver| self.name(*receiver) == "ThisExpression");
        on_this && self.around(access).is_some_and(|unit| setup.allows(unit))
    }
}
