//! The methods that method references and constant tables name.
use super::typer::Ctx;
use super::{FieldRef, MethodRef, Project};
use crate::java::design_facts::ast::{Id, Kind};
use std::collections::HashSet;

impl Project<'_> {
    pub(crate) fn reference(&self, tree: Id, ctx: &Ctx, arity: Option<usize>) -> Option<MethodRef> {
        let Kind::MemberReference {
            qualifier,
            name,
            constructor,
        } = self.ast.kind(tree)
        else {
            return None;
        };
        let base = self.ast.unparen(*qualifier);
        let ty = self.qualifier(base, ctx)?;
        if *constructor {
            return if self.types[ty].is_interface() {
                None
            } else {
                self.only_constructor(ty, arity)
            };
        }
        let unbound = self.type_name_of(base, ctx).is_some();
        self.only_method(ty, name, arity, unbound)
    }

    fn qualifier(&self, base: Id, ctx: &Ctx) -> Option<usize> {
        if let Kind::Identifier(word) = self.ast.kind(base) {
            if word == "this" {
                return Some(ctx.owner);
            }
            if word == "super" {
                return None;
            }
        }
        match self.type_name_of(base, ctx) {
            Some(named) => Some(named),
            None => self.type_of(Some(base), ctx).project(),
        }
    }

    /// The methods that the value of a static final field names, as a table of handlers does.
    pub(crate) fn table(&self, field: Option<FieldRef>) -> Vec<MethodRef> {
        let Some(field) = field else {
            return Vec::new();
        };
        let info = &self.types[field.owner].fields[field.at];
        let variable = self.ast.variable(info.node);
        let Some(value) = variable.init.filter(|_| info.is_static && self.is_final(field)) else {
            return Vec::new();
        };
        if let Some(found) = self.tables.borrow().get(&field) {
            return found.clone();
        }
        let none = HashSet::new();
        let ctx = Ctx::new(self, field.owner, &none);
        let mut found = Vec::new();
        self.named_methods(value, &ctx, 0, &mut found);
        self.tables.borrow_mut().insert(field, found.clone());
        found
    }

    fn named_methods(&self, tree: Id, ctx: &Ctx, lambdas: usize, found: &mut Vec<MethodRef>) {
        let target = match self.ast.kind(tree) {
            Kind::MemberReference { .. } => self.reference(tree, ctx, None),
            Kind::Invoke { .. } if lambdas > 0 => self.resolve(tree, ctx).map(|resolved| resolved.target),
            _ => None,
        };
        if let Some(target) = target
            && !found.contains(&target)
        {
            found.push(target);
        }
        let inside = lambdas + usize::from(matches!(self.ast.kind(tree), Kind::Lambda(..)));
        self.ast
            .children(tree, &mut |child| self.named_methods(child, ctx, inside, found));
    }
}
