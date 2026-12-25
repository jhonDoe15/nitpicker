//! The few calls whose result SpotBugs types from the receiver's type arguments rather than from the erased return
//! type: `get` of the common maps, `getKey` and `getValue` of `Map.Entry`, `next` of `Iterator`. The receiver must
//! be a local, parameter or field declared with its type arguments, or a view (`iterator`, `values`, `keySet`,
//! `entrySet`) of one; other results (`m.get(k).get(i)`, `Iterable.iterator()`) keep the erased type.
use super::values::Walk;
use crate::java::types::model::Type;
use tree_sitter::Node;

const MAPS: &[&str] = &[
    "java.util.Map",
    "java.util.HashMap",
    "java.util.TreeMap",
    "java.util.LinkedHashMap",
    "java.util.WeakHashMap",
    "java.util.IdentityHashMap",
    "java.util.SortedMap",
    "java.util.NavigableMap",
    "java.util.AbstractMap",
    "java.util.concurrent.ConcurrentMap",
    "java.util.concurrent.ConcurrentHashMap",
    "java.util.concurrent.ConcurrentSkipListMap",
];
const VIEWS: &[&str] = &["iterator", "values", "keySet", "entrySet"];

impl Walk<'_, '_> {
    /// The type SpotBugs gives a call's result when it is one of the calls above on a receiver it knows the type
    /// arguments of.
    pub fn generic_result(&self, node: Node) -> Option<Type> {
        let object = crate::java::types::expr::unwrap(node.child_by_field_name("object")?);
        let name = self.context.text(node.child_by_field_name("name")?);
        let arguments = node
            .child_by_field_name("arguments")
            .map_or(0, |list| list.named_child_count());
        let receiver = self.kind_of(object)?.name();
        let typed = match (name, arguments) {
            ("get", 1) => MAPS.contains(&receiver.as_str()),
            ("getKey" | "getValue", 0) => receiver == "java.util.Map.Entry",
            ("next", 0) => receiver == "java.util.Iterator",
            _ => false,
        };
        if !typed || !self.declared_arguments(object) {
            return None;
        }
        self.kind_of(node)
            .filter(|kind| matches!(kind, Type::Class(..) | Type::Array(_)))
    }

    fn declared_arguments(&self, node: Node) -> bool {
        match node.kind() {
            "identifier" | "field_access" => true,
            "method_invocation" => {
                let name = node
                    .child_by_field_name("name")
                    .map(|name| self.context.text(name))
                    .unwrap_or_default();
                let Some(object) = node.child_by_field_name("object").map(crate::java::types::expr::unwrap) else {
                    return false;
                };
                let iterable = self
                    .kind_of(object)
                    .is_some_and(|kind| kind.name() == "java.lang.Iterable");
                VIEWS.contains(&name) && !(name == "iterator" && iterable) && self.declared_arguments(object)
            }
            _ => false,
        }
    }
}
