use crate::java::checkstyle::added::module::{Message, Module, Unread};
use crate::java::checkstyle::layout::Layout;
use crate::java::checkstyle::report::Report;
use crate::java::checkstyle::tree::Id;

const INTERFACES: &[&str] = &["INTERFACE_DEF", "ANNOTATION_DEF"];
const STATIC_TYPES: &[&str] = &["INTERFACE_DEF", "ANNOTATION_DEF", "ENUM_DEF", "RECORD_DEF"];
const TYPES: &[&str] = &["CLASS_DEF", "INTERFACE_DEF", "ANNOTATION_DEF", "ENUM_DEF", "RECORD_DEF"];
const UNNAMED: &[&str] = &["VARIABLE_DEF", "PARAMETER_DEF", "PATTERN_VARIABLE_DEF"];

const PUBLIC: &str = "LITERAL_PUBLIC";
const PROTECTED: &str = "LITERAL_PROTECTED";
const PRIVATE: &str = "LITERAL_PRIVATE";
const STATIC: &str = "LITERAL_STATIC";
const ABSTRACT: &str = "ABSTRACT";
const FINAL: &str = "FINAL";

const STRICTFP: &str = "STRICTFP";
const NEWEST: &str = "22";
/// The releases that made every calculation strict and that brought unnamed variables.
const ALWAYS_STRICT: u32 = 17;
const UNNAMED_VARIABLES: u32 = 22;
const REDUNDANT: Message = Message::new("redundantModifier", "Redundant ''{0}'' modifier.");

/// RedundantModifier: modifiers that the language implies where they stand.
pub struct Redundant {
    module: Module,
    release: u32,
}

impl Redundant {
    pub fn of(module: Module) -> Result<Redundant, Unread> {
        let written = module.text("jdkVersion").unwrap_or(NEWEST);
        let release = written.strip_prefix("1.").unwrap_or(written);
        let release = release.parse().map_err(|_| Unread)?;
        Ok(Redundant { module, release })
    }

    pub fn find(&self, layout: &Layout, report: &mut Report) {
        let source = self.module.source("modifier");
        for id in layout.tree.ids() {
            let is_visited = visited_as(layout, id).is_some_and(|token| self.module.visits(token));
            if !is_visited || self.release < UNNAMED_VARIABLES && layout.is_unnamed_local(id) {
                continue;
            }
            for modifier in layout.redundant_modifiers(id) {
                if self.release >= ALWAYS_STRICT || layout.tree.kind(modifier) != STRICTFP {
                    let message = self.module.message(REDUNDANT, &[layout.tree.text(modifier)]);
                    layout.report_from(modifier, &source, message, report);
                }
            }
        }
    }
}

/// The token whose visit covers a declaration: a parameter belongs to its method, `catch` or lambda.
fn visited_as(layout: &Layout, id: Id) -> Option<&'static str> {
    let tree = layout.tree;
    match tree.kind(id) {
        "PARAMETER_DEF" => match tree.parent_kind(id) {
            "LITERAL_CATCH" => Some("LITERAL_CATCH"),
            _ => tree.parent(id).map(|list| match tree.parent_kind(list) {
                "LAMBDA" => "LAMBDA",
                "METHOD_DEF" => "METHOD_DEF",
                _ => "",
            }),
        },
        kind => Some(kind),
    }
}

impl Layout<'_, '_> {
    fn redundant_modifiers(&self, id: Id) -> Vec<Id> {
        let mut found = Vec::new();
        let kind = self.tree.kind(id);
        let is_type = TYPES.contains(&kind);
        let is_method = kind == "METHOD_DEF";
        let is_variable = kind == "VARIABLE_DEF";
        if is_type || is_method || kind == "CTOR_DEF" {
            self.redundant(id, &[STRICTFP], &mut found);
        }
        if STATIC_TYPES.contains(&kind) {
            self.redundant(id, &[STATIC], &mut found);
        }
        if INTERFACES.contains(&kind) {
            self.redundant(id, &[ABSTRACT], &mut found);
        }
        if INTERFACES.contains(&self.owner_kind(id)) {
            if is_variable {
                self.redundant(id, &[PUBLIC, STATIC, FINAL], &mut found);
            } else if is_method || kind == "ANNOTATION_FIELD_DEF" {
                self.redundant(id, &[PUBLIC, ABSTRACT], &mut found);
            } else if is_type {
                self.redundant(id, &[PUBLIC, STATIC], &mut found);
            }
        }
        if kind == "CTOR_DEF" {
            self.constructor_modifiers(id, &mut found);
        }
        let is_final_implied = match kind {
            "RECORD_DEF" => true,
            "RESOURCE" => self.tree.child(id, "TYPE").is_some(),
            "METHOD_DEF" => self.cannot_be_overridden(id),
            "PARAMETER_DEF" if self.is_method_parameter(id) => self.lacks_method_body(id),
            _ => self.is_unnamed_local(id),
        };
        if is_final_implied {
            self.redundant(id, &[FINAL], &mut found);
        }
        found
    }

    fn redundant(&self, id: Id, kinds: &[&str], found: &mut Vec<Id>) {
        let modifiers = self.modifiers(id).iter().copied();
        found.extend(modifiers.filter(|modifier| kinds.contains(&self.tree.kind(*modifier))));
    }

    fn modifiers(&self, id: Id) -> &[Id] {
        self.tree
            .child(id, "MODIFIERS")
            .map_or(&[], |modifiers| self.tree.children(modifiers))
    }

    /// The type, `new` or enum constant whose body directly holds a declaration.
    fn owner(&self, id: Id) -> Option<Id> {
        let body = self
            .tree
            .parent(id)
            .filter(|body| self.tree.kind(*body) == "OBJBLOCK")?;
        self.tree.parent(body)
    }

    fn owner_kind(&self, id: Id) -> &'static str {
        self.owner(id).map_or("", |owner| self.tree.kind(owner))
    }

    fn is_method_parameter(&self, id: Id) -> bool {
        let list = self
            .tree
            .parent(id)
            .filter(|list| self.tree.kind(*list) == "PARAMETERS");
        list.is_some_and(|list| self.tree.parent_kind(list) != "LAMBDA")
    }

    fn lacks_method_body(&self, parameter: Id) -> bool {
        let method = self.tree.parent(parameter).and_then(|list| self.tree.parent(list));
        method
            .is_some_and(|method| self.tree.kind(method) == "METHOD_DEF" && self.tree.child(method, "SLIST").is_none())
    }

    fn is_unnamed_local(&self, id: Id) -> bool {
        UNNAMED.contains(&self.tree.kind(id)) && self.is_unnamed(id)
    }

    fn is_unnamed(&self, id: Id) -> bool {
        let name = self.tree.child(id, "IDENT");
        name.is_some_and(|name| self.tree.text(name) == "_")
    }

    /// Whether `final` adds nothing to a method: a private one, one of an anonymous or final class, and a static one of
    /// an enum. The class of a method in a record or an interface is the one around these.
    fn cannot_be_overridden(&self, method: Id) -> bool {
        if self
            .modifiers(method)
            .iter()
            .any(|modifier| self.is_safe_varargs(*modifier))
        {
            return false;
        }
        if self.has_modifier(method, PRIVATE) || matches!(self.owner_kind(method), "LITERAL_NEW" | "ENUM_CONSTANT_DEF")
        {
            return true;
        }
        let mut above = std::iter::successors(self.tree.parent(method), |above| self.tree.parent(*above));
        above
            .find(|above| matches!(self.tree.kind(*above), "CLASS_DEF" | "ENUM_DEF"))
            .is_some_and(|holder| match self.tree.kind(holder) {
                "ENUM_DEF" => self.has_modifier(method, STATIC),
                _ => self.has_modifier(holder, FINAL),
            })
    }

    fn is_safe_varargs(&self, modifier: Id) -> bool {
        self.tree.kind(modifier) == "ANNOTATION"
            && self
                .tree
                .child(modifier, "IDENT")
                .is_some_and(|name| self.tree.text(name) == "SafeVarargs")
    }

    fn constructor_modifiers(&self, id: Id, found: &mut Vec<Id>) {
        let Some(owner) = self.owner(id) else { return };
        if self.tree.kind(owner) == "ENUM_DEF" {
            self.redundant(id, &[PUBLIC, PROTECTED, PRIVATE], found);
        } else if !self.has_modifier(owner, PROTECTED) && !self.is_public(owner) {
            self.redundant(id, &[PUBLIC], found);
        }
    }

    /// Whether a type and every type around it is public, as a type in an interface is.
    fn is_public(&self, id: Id) -> bool {
        let mut at = Some(id);
        while let Some(id) = at {
            let is_member = self.owner_kind(id) == "INTERFACE_DEF";
            if !is_member && !self.has_modifier(id, PUBLIC) {
                return false;
            }
            at = match self.tree.parent_kind(id) {
                "OBJBLOCK" => self.owner(id),
                "COMPILATION_UNIT" => None,
                _ => return false,
            };
        }
        true
    }
}
