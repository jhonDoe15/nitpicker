//! The method a call or a `new` runs.
use super::lookup::Found;
use super::typer::Ctx;
use super::{MethodRef, Project};
use crate::java::design_facts::ast::{Ast, Id, Kind};

#[derive(Clone)]
pub(crate) struct Resolved {
    pub target: MethodRef,
    pub receiver: Option<String>,
}

fn of(found: Found, receiver: Option<String>) -> Option<Resolved> {
    found.method().map(|target| Resolved { target, receiver })
}

fn is_word(ast: &Ast, id: Id, words: &[&str]) -> bool {
    matches!(ast.kind(id), Kind::Identifier(name) if words.contains(&name.as_str()))
}

fn is_self(ast: &Ast, base: Id) -> bool {
    is_word(ast, base, &["this", "super"]) || matches!(ast.kind(base), Kind::Select(_, name) if name == "this")
}

/// Whether a call names no receiver but this object.
pub(crate) fn on_self(ast: &Ast, select: Id) -> bool {
    match ast.kind(select) {
        Kind::Select(base, _) => is_self(ast, ast.unparen(*base)),
        _ => true,
    }
}

impl Project<'_> {
    /// The target of a method invocation or class instance creation, remembered for the node.
    pub(crate) fn resolve(&self, tree: Id, ctx: &Ctx) -> Option<Resolved> {
        if let Some(found) = self.calls.borrow().get(&tree) {
            return found.clone();
        }
        let found = match self.ast.kind(tree) {
            Kind::NewClass { ty, arguments, .. } => self.creation(*ty, arguments.len(), ctx),
            Kind::Invoke { select, arguments, .. } => match self.ast.kind(*select) {
                Kind::Identifier(name) => self.bare_call(name, arguments.len(), ctx),
                Kind::Select(base, name) => self.qualified_call(self.ast.unparen(*base), name, arguments.len(), ctx),
                _ => None,
            },
            _ => None,
        };
        self.calls.borrow_mut().insert(tree, found.clone());
        found
    }

    fn creation(&self, ty: Id, count: usize, ctx: &Ctx) -> Option<Resolved> {
        let found = self.resolve_tree(Some(ty), ctx.site())?;
        if self.types[found].is_interface() {
            return None;
        }
        of(self.constructor(found, count), None)
    }

    fn bare_call(&self, name: &str, count: usize, ctx: &Ctx) -> Option<Resolved> {
        match name {
            "this" => of(self.constructor(ctx.owner, count), None),
            "super" => of(self.constructor(self.superclass(ctx.owner)?, count), None),
            _ => self.named_call(name, count, ctx),
        }
    }

    fn named_call(&self, name: &str, count: usize, ctx: &Ctx) -> Option<Resolved> {
        let mut current = Some(ctx.owner);
        while let Some(index) = current {
            match self.find_method(index, name, count) {
                Found::Ambiguous => return None,
                Found::None if self.incomplete(index) => return None,
                Found::None => {}
                Found::Method(target) => {
                    let own = index == ctx.owner && !self.method(target).is_static();
                    return Some(Resolved {
                        target,
                        receiver: own.then(|| "this".to_string()),
                    });
                }
            }
            current = self.types[index].outer;
        }
        self.static_imported(name, count, ctx)
    }

    fn static_imported(&self, name: &str, count: usize, ctx: &Ctx) -> Option<Resolved> {
        let unit = &self.units[self.types[ctx.owner].unit];
        let suffix = format!(".{name}");
        let single = unit
            .static_single
            .iter()
            .filter_map(|member| member.strip_suffix(&suffix));
        let owners = single.chain(unit.static_on_demand.iter().map(String::as_str));
        let mut candidates: Vec<MethodRef> = Vec::new();
        for owner in owners {
            let Some(found) = self
                .find(owner)
                .and_then(|owner| self.find_method(owner, name, count).method())
            else {
                continue;
            };
            if self.method(found).is_static() && !candidates.contains(&found) {
                candidates.push(found);
            }
        }
        match candidates[..] {
            [target] => Some(Resolved { target, receiver: None }),
            _ => None,
        }
    }

    fn qualified_call(&self, base: Id, name: &str, count: usize, ctx: &Ctx) -> Option<Resolved> {
        let ast = &self.ast;
        let own = match ast.kind(base) {
            Kind::Identifier(word) if word == "super" => self.superclass(ctx.owner),
            Kind::Identifier(word) if word == "this" => Some(ctx.owner),
            Kind::Select(outer, word) if word == "this" => self.resolve_tree(Some(*outer), ctx.site()),
            _ => None,
        };
        if let Some(own) = own {
            let receiver = matches!(ast.kind(base), Kind::Identifier(_)).then(|| "this".to_string());
            return of(self.find_method(own, name, count), receiver);
        }
        if is_self(ast, base) {
            return None;
        }
        if let Some(named) = self.type_name_of(base, ctx) {
            let target = self.find_method(named, name, count).method()?;
            return self
                .method(target)
                .is_static()
                .then_some(Resolved { target, receiver: None });
        }
        let ty = self.type_of(Some(base), ctx).project()?;
        of(self.find_method(ty, name, count), self.key_of(base, ctx))
    }
}
