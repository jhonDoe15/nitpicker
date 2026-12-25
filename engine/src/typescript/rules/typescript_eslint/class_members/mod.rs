//! `no-unused-private-class-members`: a `#name` or `private` member of a class that nothing in the class reads. The
//! walk is typescript-eslint's `classScopeAnalyzer`: `this`, a variable that holds `this`, a parameter typed as the
//! class and the class's own name all lead to its members, and a function of its own rebinds `this`.
//!
//! Known differences, all of them reports the original gives and this rule does not: a `private` member read from an
//! object whose type the walk cannot tell, through a name worked out at run time or as part of the whole object
//! (`...this`, `JSON.stringify(this)`), one a static field reads through `this`, one with a decorator, a `declare`
//! field, a component the class renders as `<this.name />`, a name that marks the type (`#brand`, `__nominal`), and
//! one whose value decides whether a call runs (`this.closing ??= close()`).
mod held;
mod keys;
mod members;
mod receivers;
mod usage;

use crate::typescript::rules::Context;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use held::{Held, annotated_class, held_by};
use keys::Key;
use members::{Member, Members};
use oxc_semantic::SymbolId;
use receivers::{Receivers, annotation_of};
use std::collections::HashMap;

pub const RULE: &str = "@typescript-eslint/no-unused-private-class-members";

type At = usize;

#[derive(Clone, Copy, PartialEq)]
enum Side {
    Instance,
    Static,
}

/// A class, or a place whose `this` is its own: the class `this` stands for there, if any.
struct Scope {
    upper: Option<At>,
    class: Option<At>,
    this: Option<At>,
    side: Side,
}

struct Class<'v> {
    name: Option<String>,
    members: Members<'v>,
}

struct Walk<'r, 'a, 'v> {
    names: &'r Scopes<'a, 'v>,
    scopes: Vec<Scope>,
    classes: Vec<Class<'v>>,
    held: HashMap<SymbolId, Held>,
    /// Names in brackets that code outside every class reads or writes, as TypeScript lets it.
    outside: Vec<(Key, bool)>,
}

fn is_function(node: Node) -> bool {
    node.is("FunctionDeclaration") || node.is("FunctionExpression")
}

fn is_class(node: Node) -> bool {
    node.is("ClassDeclaration") || node.is("ClassExpression")
}

impl<'r, 'a, 'v> Walk<'r, 'a, 'v> {
    /// The nearest class around `at` with this name.
    fn class_named(&self, at: At, name: &str) -> Option<At> {
        self.outwards(at)
            .find_map(|scope| scope.class.filter(|class| self.classes[*class].name.as_deref() == Some(name)))
    }

    fn outwards(&self, at: At) -> impl Iterator<Item = &Scope> {
        std::iter::successors(Some(&self.scopes[at]), |scope| scope.upper.map(|upper| &self.scopes[upper]))
    }

    fn opened(&mut self, scope: Scope) -> At {
        self.scopes.push(scope);
        self.scopes.len() - 1
    }

    fn class_scope(&mut self, node: Node<'v>, upper: At) -> At {
        let name = node.node("id").and_then(|id| id.name()).map(|name| name.into_owned());
        self.classes.push(Class { name, members: Members::of(node) });
        let class = Some(self.classes.len() - 1);
        self.opened(Scope { upper: Some(upper), class, this: class, side: Side::Instance })
    }

    /// The class `this` stands for in a function or static block, and on which side.
    fn rebound(&self, node: Node<'v>, upper: At) -> (Option<At>, Side) {
        let class = self.scopes[upper].class;
        if node.is("StaticBlock") {
            return (class, Side::Static);
        }
        let member = node.parent().filter(|parent| {
            (parent.is("MethodDefinition") || parent.is("PropertyDefinition")) && parent.node("value") == Some(node)
        });
        if let Some(member) = member {
            return (class, if member.flag("static") { Side::Static } else { Side::Instance });
        }
        let declared = node
            .nodes("params")
            .first()
            .copied()
            .filter(|first| first.is("Identifier") && first.name().as_deref() == Some("this"));
        let named =
            declared.and_then(annotation_of).and_then(annotated_class).filter(|(_, side)| *side == Side::Instance);
        (named.and_then(|(name, _)| self.class_named(upper, &name)), Side::Instance)
    }

    /// The class whose members `object.name` reads or writes, with their side.
    fn class_of(&mut self, object: Node<'v>, at: At) -> Option<(At, Side)> {
        let scope = &self.scopes[at];
        if object.is("ThisExpression") {
            return scope.this.map(|class| (class, scope.side));
        }
        if !object.is("Identifier") {
            return None;
        }
        if let Some(class) = self.class_named(at, &object.name()?) {
            return Some((class, Side::Static));
        }
        let variable = self.names.variable_named(object)?;
        match self.held.entry(variable).or_insert_with(|| held_by(self.names, variable)).clone() {
            Held::This => self.scopes[at].this.map(|class| (class, self.scopes[at].side)),
            Held::Class(name, side) => self.class_named(at, &name).map(|class| (class, side)),
            Held::Unknown => None,
        }
    }

    fn member(&mut self, (class, side): (At, Side), key: &Key) -> Option<&mut Member<'v>> {
        self.classes[class].members.on(side).get_mut(key)
    }

    fn member_expression(&mut self, node: Node<'v>, at: At) {
        let (Some(property), Some(object)) = (node.node("property"), node.node("object")) else { return };
        if property.is("PrivateIdentifier") {
            return;
        }
        let class = self.class_of(object, at);
        let Some(name) = keys::member_name(property, node.flag("computed")) else {
            class.into_iter().for_each(|(class, _)| self.classes[class].members.read_all());
            return;
        };
        let writes = usage::is_write(node);
        if let Some(member) = class.and_then(|class| self.member(class, &name.key)) {
            member.count(writes);
        } else if object.is("ThisExpression") && class.is_some() {
            self.count_around(at, &name.key, writes);
        } else if self.classes_around(at).next().is_none() {
            self.outside.extend(node.flag("computed").then_some((name.key, writes)));
        } else if !self.receivers().is_other(object, &self.names_around(at)) {
            self.count_around(at, &name.key, writes);
        }
    }

    fn receivers(&self) -> Receivers<'r, 'a, 'v> {
        Receivers { names: self.names }
    }

    fn classes_around(&self, at: At) -> impl Iterator<Item = At> {
        self.outwards(at).filter_map(|scope| scope.class)
    }

    fn names_around(&self, at: At) -> Vec<&str> {
        self.classes_around(at).filter_map(|class| self.classes[class].name.as_deref()).collect()
    }

    /// A use of the name on an object that may be of any class around it.
    fn count_around(&mut self, at: At, key: &Key, writes: bool) {
        let around: Vec<At> = self.classes_around(at).collect();
        for class in around {
            self.classes[class].members.count(key, writes);
        }
    }

    fn private_name(&mut self, node: Node<'v>, at: At) {
        let Some(parent) = node.parent() else { return };
        let declares = parent.is("MethodDefinition") || parent.is("PropertyDefinition");
        if declares && parent.node("key") == Some(node) {
            return;
        }
        let Some(name) = keys::member_name(node, false) else { return };
        let reached: Vec<At> = self.outwards(at).filter_map(|scope| scope.this).collect();
        for class in reached {
            for side in [Side::Instance, Side::Static] {
                if let Some(member) = self.member((class, side), &name.key) {
                    member.count(usage::is_write(parent));
                    return;
                }
            }
        }
    }

    /// `const { name } = this`, and a pattern that takes names from an object that may be of the class.
    fn pattern(&mut self, pattern: Node<'v>, at: At) {
        let parent = pattern.parent();
        let source = parent.and_then(|parent| match parent.kind() {
            "VariableDeclarator" if parent.node("id") == Some(pattern) => parent.node("init"),
            "AssignmentExpression" | "AssignmentPattern" if parent.node("left") == Some(pattern) => {
                parent.node("right")
            }
            _ => None,
        });
        let from_this = source.is_some_and(|source| source.is("ThisExpression"));
        if self.classes_around(at).next().is_none()
            || (!from_this && self.receivers().is_other_source(pattern, &self.names_around(at)))
        {
            return;
        }
        for property in pattern.nodes("properties") {
            let key = property.node("key").and_then(|key| keys::member_name(key, property.flag("computed")));
            match key {
                Some(name) => self.count_around(at, &name.key, false),
                None if from_this => self.read_all(at),
                None => {}
            }
        }
    }

    /// `...this` and a call that reads every field of `this`.
    fn read_all(&mut self, at: At) {
        if let Some(class) = self.scopes[at].this {
            self.classes[class].members.read_all();
        }
    }

    fn visit(&mut self, node: Node<'v>, at: At) -> At {
        match node.kind() {
            "MemberExpression" => self.member_expression(node, at),
            "PrivateIdentifier" => self.private_name(node, at),
            "ObjectPattern" => self.pattern(node, at),
            "JSXMemberExpression" => {
                if let Some(name) = node.node("property").and_then(|property| keys::member_name(property, false)) {
                    self.count_around(at, &name.key, false);
                }
            }
            "SpreadElement" if node.node("argument").is_some_and(|spread| spread.is("ThisExpression")) => {
                self.read_all(at)
            }
            "CallExpression" if usage::reads_whole_arguments(node) => {
                if node.nodes("arguments").iter().any(|argument| argument.is("ThisExpression")) {
                    self.read_all(at);
                }
            }
            _ if is_class(node) => return self.class_scope(node, at),
            _ if is_function(node) || node.is("StaticBlock") => {
                let (this, side) = self.rebound(node, at);
                return self.opened(Scope { upper: Some(at), class: None, this, side });
            }
            _ => {}
        }
        at
    }
}

pub fn check(context: &mut Context) {
    let Some((view, names)) = context.estree else { return };
    if !view.nodes().any(is_class) {
        return;
    }
    let mut walk = Walk { names, scopes: Vec::new(), classes: Vec::new(), held: HashMap::new(), outside: Vec::new() };
    let outermost = walk.opened(Scope { upper: None, class: None, this: None, side: Side::Instance });
    let mut waiting = vec![(view.program(), outermost)];
    while let Some((node, at)) = waiting.pop() {
        let inside = walk.visit(node, at);
        waiting.extend(node.children().into_iter().map(|child| (child, inside)));
    }
    for (key, writes) in std::mem::take(&mut walk.outside) {
        walk.classes.iter_mut().for_each(|class| class.members.count(&key, writes));
    }
    let unused: Vec<(u32, u32, String)> = walk
        .classes
        .iter()
        .flat_map(|class| class.members.unused())
        .map(|name| (name.node.start(), name.node.end(), name.text.clone()))
        .collect();
    for (start, end, name) in unused {
        context.report_range(
            RULE,
            start,
            Some(end),
            format!("Private class member '{name}' is defined but never used."),
        );
    }
}
