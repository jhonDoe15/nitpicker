//! The places that take several members of a class at once: patterns, spreads, loops over the keys, and types.
use super::keys::{Key, member_name};
use super::{At, Walk, usage};
use crate::typescript::rules::support::view::Node;

impl<'v> Walk<'_, '_, 'v> {
    /// `const { name } = this`, and a pattern that takes names from an object that may be of the class.
    pub(super) fn pattern(&mut self, pattern: Node<'v>, at: At) {
        let parent = pattern.parent();
        let source = parent.and_then(|parent| match parent.kind() {
            "VariableDeclarator" if parent.node("id") == Some(pattern) => parent.node("init"),
            "AssignmentExpression" | "AssignmentPattern" if parent.node("left") == Some(pattern) => {
                parent.node("right")
            }
            _ => None,
        });
        let this = source.filter(|source| usage::bare(*source).is("ThisExpression"));
        if self.classes_around(at).next().is_none()
            || (this.is_none() && self.receivers().is_other_source(pattern, &self.names_around(at)))
        {
            return;
        }
        for property in pattern.nodes("properties") {
            match property
                .node("key")
                .and_then(|key| member_name(key, property.flag("computed")))
            {
                Some(name) => self.count_around(at, &name.key, false),
                None => self.read_whole(source, at),
            }
        }
    }

    /// `...this`, `for (const key in this)` and a call that reads every field of `this`.
    pub(super) fn read_whole(&mut self, objects: impl IntoIterator<Item = Node<'v>>, at: At) {
        for object in objects {
            if let Some((class, _)) = self.class_of(object, at) {
                self.classes[class].members.read_all();
            }
        }
    }

    /// `Basket['items']`: the compiler needs the member that a type takes from the class.
    pub(super) fn member_type(&mut self, access: Node<'v>) {
        let mut waiting: Vec<Node> = access.node("indexType").into_iter().collect();
        while let Some(index) = waiting.pop() {
            match index.kind() {
                "TSUnionType" => waiting.extend(index.nodes("types")),
                "TSLiteralType" => {
                    let name = index.node("literal").and_then(|literal| member_name(literal, true));
                    self.outside
                        .extend(name.map(|name| -> (Key, bool) { (name.key, false) }));
                }
                _ => {}
            }
        }
    }
}
