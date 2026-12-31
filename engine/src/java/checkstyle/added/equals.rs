use crate::java::checkstyle::layout::Layout;
use crate::java::checkstyle::report::Report;
use crate::java::checkstyle::tree::Id;

const CHECK: &str = "coding.EqualsHashCodeCheck";

impl Layout<'_, '_> {
    /// EqualsHashCode: a type body that implements `equals(Object)` or `hashCode()` without the other.
    pub fn equals_without_hash_code(&self, body: Id, report: &mut Report) {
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
        let message = |has: &str, lacks: &str| {
            format!("Definition of '{has}()' without corresponding definition of '{lacks}()'.")
        };
        match (equals, hash_code) {
            (Some(equals), None) => self.report_token(equals, CHECK, &message("equals", "hashCode"), report),
            (None, Some(hash_code)) => self.report_token(hash_code, CHECK, &message("hashCode", "equals"), report),
            _ => {}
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
