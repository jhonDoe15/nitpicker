use crate::java::checkstyle::added::module::{Message, Module};
use crate::java::checkstyle::layout::Layout;
use crate::java::checkstyle::report::Report;
use crate::java::checkstyle::tree::Id;

const NO_HASH_CODE: Message = Message::new(
    "equals.noHashCode",
    "Definition of ''equals()'' without corresponding definition of ''hashCode()''.",
);
const NO_EQUALS: Message = Message::new(
    "equals.noEquals",
    "Definition of ''hashCode()'' without corresponding definition of ''equals()''.",
);

impl Layout<'_, '_> {
    pub fn equals_and_hash_codes(&self, module: &Module, report: &mut Report) {
        let source = module.source("coding");
        for body in self.tree.ids().filter(|id| self.tree.kind(*id) == "OBJBLOCK") {
            if let Some((method, message)) = self.lonely(body) {
                self.report_from(method, &source, module.message(message, &[]), report);
            }
        }
    }

    /// The `equals(Object)` or `hashCode()` that a type body implements without the other.
    fn lonely(&self, body: Id) -> Option<(Id, Message)> {
        let methods = self.tree.children(body).iter().copied();
        let methods = methods.filter(|id| self.tree.kind(*id) == "METHOD_DEF" && self.is_implemented(*id));
        let (mut equals, mut hash_code) = (None, None);
        for method in methods {
            match self.tree.child(method, "IDENT").map(|name| self.tree.text(name)) {
                Some("equals") if self.compares_objects(method) => equals = Some(method),
                Some("hashCode") if self.parameters(method).is_empty() => hash_code = Some(method),
                _ => {}
            }
        }
        match (equals, hash_code) {
            (Some(equals), None) => Some((equals, NO_HASH_CODE)),
            (None, Some(hash_code)) => Some((hash_code, NO_EQUALS)),
            _ => None,
        }
    }

    fn is_implemented(&self, method: Id) -> bool {
        self.tree.child(method, "SLIST").is_some() || self.has_modifier(method, "LITERAL_NATIVE")
    }

    fn parameters(&self, method: Id) -> &[Id] {
        self.tree
            .child(method, "PARAMETERS")
            .map_or(&[], |parameters| self.tree.children(parameters))
    }

    fn compares_objects(&self, method: Id) -> bool {
        let [parameter] = self.parameters(method) else {
            return false;
        };
        !self.has_modifier(method, "LITERAL_STATIC")
            && self.tree.kind(*parameter) == "PARAMETER_DEF"
            && self
                .tree
                .child(*parameter, "TYPE")
                .is_some_and(|written| self.names_object(written))
    }

    /// Whether a type is `Object` or `java.lang.Object`, an array of neither.
    fn names_object(&self, written: Id) -> bool {
        let tree = self.tree;
        if tree.child(written, "ARRAY_DECLARATOR").is_some() {
            return false;
        }
        tree.child(written, "IDENT")
            .is_some_and(|name| tree.text(name) == "Object")
            || tree
                .child(written, "DOT")
                .and_then(|dot| self.dotted(dot))
                .is_some_and(|path| path == "java.lang.Object")
    }
}
