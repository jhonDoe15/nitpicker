use super::{ABSTRACT, INTERFACE, View};
use crate::java::index::summary::{Role, Symbol};

impl View<'_> {
    pub fn open_bodies(&self) -> Vec<Symbol> {
        let types = self.types.keys().copied();
        let mut open: Vec<Symbol> = types.filter(|name| self.declared_twice_below(*name)).collect();
        for (method, overriders) in &self.overriders {
            let bodied = self
                .members
                .get(method)
                .is_some_and(|member| member.access & ABSTRACT == 0);
            let in_class = self
                .declaring(*method)
                .is_some_and(|(access, _)| access & INTERFACE == 0);
            let shipped = |name: &Symbol| self.declaring(*name).is_none_or(|(_, role)| role != Role::Test);
            if bodied && in_class && overriders.iter().any(shipped) {
                open.push(*method);
            }
        }
        open
    }

    fn declaring(&self, member: Symbol) -> Option<(u32, Role)> {
        let found = self.owner_of(member).and_then(|owner| self.type_of(owner))?;
        Some((found.access, found.role))
    }

    fn declared_twice_below(&self, name: Symbol) -> bool {
        let twice = |name: Symbol| matches!(self.types.get(&name), Some(None));
        twice(name) || self.below(name).into_iter().any(twice)
    }
}
