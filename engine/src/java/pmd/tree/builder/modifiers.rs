//! Modifier lists and the annotations in them.
use super::{Builder, find, flag, is_annotation, list, text};
use crate::engine::nodes::sitter::code_children;
use crate::engine::source::children;
use crate::java::fields::Fields;
use tree_sitter::Node;

const ORDER: &[&str] = &[
    "public",
    "protected",
    "private",
    "sealed",
    "non-sealed",
    "abstract",
    "static",
    "final",
    "synchronized",
    "native",
    "default",
    "strictfp",
    "transient",
    "volatile",
];

pub fn visibility(effective: &[&'static str]) -> &'static str {
    ["public", "protected", "private"]
        .into_iter()
        .find(|level| effective.contains(level))
        .unwrap_or("package")
}

impl<'t> Builder<'_, 't> {
    /// The modifier list of a declaration; returns the effective modifiers.
    pub fn modifiers(&mut self, parent: u32, declaration: Node<'t>, implicit: &[&'static str]) -> Vec<&'static str> {
        let written = find(declaration, "modifiers");
        let first = declaration
            .field("type")
            .filter(|_| declaration.kind() == "enhanced_for_statement");
        let bare = first.unwrap_or(declaration).start_byte();
        let id = self.modifier_list(parent, bare, &[]);
        if let Some(written) = written {
            (self.node(id).start, self.node(id).end) = super::range(written);
        }
        let mut explicit: Vec<&'static str> = Vec::new();
        for part in written.map_or_default(children) {
            if is_annotation(part) {
                self.annotation(id, part);
            } else {
                explicit.extend(ORDER.iter().find(|known| **known == part.kind()));
            }
        }
        let rank = |modifier: &&'static str| ORDER.iter().position(|known| known == modifier);
        explicit.sort_by_key(rank);
        let mut effective = explicit.clone();
        effective.extend(implicit.iter().filter(|modifier| !explicit.contains(modifier)));
        effective.sort_by_key(rank);
        effective.dedup();
        self.set(id, "ExplicitModifiers", list(&explicit));
        self.set(id, "EffectiveModifiers", list(&effective));
        effective
    }

    /// A modifier list the source does not write as one; it is empty text at `start`.
    pub fn modifier_list(&mut self, parent: u32, start: usize, modifiers: &[&str]) -> u32 {
        let id = self.open(parent, "ModifierList", None, start, start);
        self.set(id, "ExplicitModifiers", list(modifiers));
        self.set(id, "EffectiveModifiers", list(modifiers));
        id
    }

    /// The modifier list of a package declaration, which can hold annotations only.
    pub fn package_modifiers(&mut self, parent: u32, declaration: Node<'t>) {
        let mut notes = code_children(declaration);
        notes.retain(|part| is_annotation(*part));
        let id = self.modifier_list(parent, notes.first().unwrap_or(&declaration).start_byte(), &[]);
        if let Some(last) = notes.last() {
            self.node(id).end = last.end_byte();
        }
        for note in notes {
            self.annotation(id, note);
        }
    }

    pub fn annotation(&mut self, parent: u32, node: Node<'t>) {
        let id = self.at(parent, "Annotation", node);
        if let Some(name) = node.field("name") {
            self.named_type(id, name);
            let simple = self.text(name).rsplit('.').next().unwrap_or_default();
            self.set(id, "SimpleName", text(simple.trim()));
        }
        if let Some(arguments) = node.field("arguments") {
            let members = self.at(id, "AnnotationMemberList", arguments);
            for kid in code_children(arguments) {
                self.member_value_pair(members, kid);
            }
            self.set_size(members);
        }
    }

    /// A member of an annotation, `key = value` or the value of `value` alone.
    fn member_value_pair(&mut self, parent: u32, node: Node<'t>) {
        let id = self.at(parent, "MemberValuePair", node);
        let is_pair = node.kind() == "element_value_pair";
        let (name, value) = if is_pair {
            (
                node.field("key").map_or_default(|key| self.text(key)),
                node.field("value"),
            )
        } else {
            ("value", Some(node))
        };
        self.set_name(id, name);
        self.set(id, "Shorthand", flag(!is_pair));
        if let Some(value) = value {
            self.member_value(id, value);
        }
    }

    pub fn member_value(&mut self, parent: u32, node: Node<'t>) {
        match node.kind() {
            "element_value_array_initializer" => {
                let id = self.at(parent, "MemberValueArrayInitializer", node);
                for kid in code_children(node) {
                    self.member_value(id, kid);
                }
            }
            "annotation" | "marker_annotation" => self.annotation(parent, node),
            _ => {
                self.expr(parent, node);
            }
        }
    }
}
