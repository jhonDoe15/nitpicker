//! The fields of a class that hold a list, map or object of their own.
use super::Flow;
use super::effects::Effects;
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
        let own = field.is_private && field.value.is_some_and(|value| code.is_new(value)) && code.keeps_own(name);
        own.then_some(Root::Field(module, class, place))
    }

    /// What reading or setting a member does when a getter or setter of a class of the project stands behind it.
    pub(super) fn accessed(&self, module: usize, object: Id, name: &str, found: &mut Effects) {
        for (home, function) in self.world.accessors(module, object, name) {
            let summary = self.summary(home, function);
            found.is_unread |= !summary.is_known() || !summary.writes.is_empty() || !summary.assigns.is_empty();
            found.varies |= summary.varies;
            found.reads.extend(summary.reads);
        }
    }

    /// A member of `this` that is a method, or a field that holds no other field of the class.
    pub(super) fn is_kept_apart(&self, module: usize, object: Id, name: &str) -> bool {
        let code = self.world.module(module);
        let Some(class) = self.world.class_at(module, object).map(|class| &code.classes[class]) else {
            return false;
        };
        class.fields.iter().any(|field| field.name == name) || class.methods.iter().any(|(known, _)| known == name)
    }

    /// Whether the fields of a new object hold nothing but new objects and what its constructor is given.
    pub(super) fn is_self_made(&self, module: usize, class: usize) -> bool {
        let code = self.world.module(module);
        let class = &code.classes[class];
        let fields = class.fields.iter().filter_map(|field| field.value);
        let mut starts = fields.filter(|value| !matches!(code.kind(*value), Kind::Function(_)));
        let reads_nothing = |done: &Effects| done.is_known() && done.reads.is_empty();
        !class.extends
            && starts.all(|value| reads_nothing(&self.region(module, value)))
            && class
                .constructor
                .is_none_or(|constructor| reads_nothing(&self.summary(module, constructor)))
    }
}
