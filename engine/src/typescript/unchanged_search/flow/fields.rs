//! The fields of a class that hold a list, map or object of their own.
use super::Flow;
use super::values::Root;
use crate::typescript::unchanged_search::code::{Id, Kind};

impl Flow {
    /// A private field that only ever holds the list, map or object it starts as.
    pub(super) fn own_field(&self, module: usize, object: Id, name: &str) -> Option<Root> {
        let code = self.world.module(module);
        if !matches!(code.kind(object), Kind::This) {
            return None;
        }
        let class = self.world.class_at(module, object)?;
        let place = code.classes[class].fields.iter().position(|field| field.name == name)?;
        let field = &code.classes[class].fields[place];
        let is_new = |value: Id| match code.kind(value) {
            Kind::Array(items) => items.is_empty(),
            Kind::Object(entries) => entries.is_empty(),
            Kind::Call { given, makes, .. } => *makes && given.is_empty(),
            _ => false,
        };
        let replaced = || {
            code.nodes.iter().any(|node| {
                let Kind::Assign { target, value, .. } = node.kind else { return false };
                matches!(code.kind(target), Kind::Member { name: written, .. } if written == name) && !is_new(value)
            })
        };
        let own = field.is_private && field.value.is_some_and(is_new) && !replaced() && !self.is_shared(module, name);
        own.then_some(Root::Field(module, class, place))
    }

    /// The list, map or object of a field also gets another name.
    fn is_shared(&self, module: usize, name: &str) -> bool {
        let code = self.world.module(module);
        (0..code.nodes.len()).any(|id| {
            let Kind::Member { object, name: used } = code.kind(id) else { return false };
            used == name
                && matches!(code.kind(*object), Kind::This)
                && match code.kind(code.parent(id)) {
                    Kind::Assign { value, .. } => *value == id,
                    Kind::Call { callee, given, .. } => {
                        *callee != id && !given.iter().any(|item| item.value == id && item.spread)
                    }
                    Kind::Array(items) => !items.iter().any(|item| item.value == id && item.spread),
                    Kind::Object(_) | Kind::Declare { .. } | Kind::Choice { .. } => true,
                    _ => false,
                }
        })
    }

    /// A member of `this` that is a method, or a field that holds no other field of the class.
    pub(super) fn is_kept_apart(&self, module: usize, object: Id, name: &str) -> bool {
        let code = self.world.module(module);
        let Some(class) = self.world.class_at(module, object).map(|class| &code.classes[class]) else { return false };
        class.fields.iter().any(|field| field.name == name) || class.methods.iter().any(|(known, _)| known == name)
    }
}
