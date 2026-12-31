//! The types of a bean's members, as they are compared: wildcards keep their bounds, and a type variable of a method is
//! another one than a variable of that name elsewhere.
use crate::java::pmd::coded::ctx::Ctx;
use crate::java::pmd::coded::message::receiver;
use crate::java::types::model::{OBJECT, Type};
use crate::java::types::scope::Resolver;

pub struct Types<'c, 'm, 'a, 't> {
    pub ctx: &'c Ctx<'m, 'a, 't>,
    resolver: Resolver<'a>,
}

/// `? extends Object` is `?`.
pub fn normal(kind: Type) -> Type {
    match kind {
        Type::Bounded(false, bound) if bound.erased() == Type::class(OBJECT) && !bound.mentions_variable() => {
            Type::Wildcard
        }
        Type::Bounded(lower, bound) => Type::Bounded(lower, Box::new(normal(*bound))),
        Type::Array(element) => Type::Array(Box::new(normal(*element))),
        Type::Class(name, arguments) => Type::Class(name, arguments.into_iter().map(normal).collect()),
        other => other,
    }
}

fn arrays(kind: Type, dimensions: usize) -> Type {
    (0..dimensions).fold(kind, |kind, _| Type::Array(Box::new(kind)))
}

impl<'c, 'm, 'a, 't> Types<'c, 'm, 'a, 't> {
    pub fn new(ctx: &'c Ctx<'m, 'a, 't>) -> Self {
        let resolver = ctx.machine.resolver.printing();
        Types { ctx, resolver }
    }

    /// The type a node stands for; one that is not found is known by its name.
    fn written(&self, node: u32) -> Option<Type> {
        if self.ctx.is(node, "ArrayType") {
            let element = self.written(self.ctx.nth(node, 0)?)?;
            return Some(arrays(element, self.dimensions(node)));
        }
        let source = self.ctx.tree.nodes[node as usize].source?;
        let found = self.resolver.generic_type_node(source).map(normal);
        found.or_else(|| Some(Type::class(&format!("*{}", self.resolver.file.text_of(source)))))
    }

    fn dimensions(&self, node: u32) -> usize {
        let list = self.ctx.kid(node, "ArrayDimensions");
        list.map_or(0, |list| self.ctx.kids(list).len())
    }

    /// The type with the type variables that the method declares told apart from others.
    fn of_method(&self, method: u32, kind: Type) -> Type {
        let ctx = self.ctx;
        let list = ctx.kid(method, "TypeParameters");
        let names = list.map_or_default(|list| ctx.kids(list)).iter();
        let own = names.map(|parameter| ctx.text(*parameter, "Name"));
        let named = own.map(|name| (name.clone(), Type::Variable(format!("{name} of {method}"))));
        kind.substitute(&named.collect())
    }

    pub fn parameters(&self, method: u32) -> Vec<u32> {
        let formals = self.ctx.formal_parameters(method);
        formals.filter(|formal| !receiver(self.ctx, *formal)).collect()
    }

    pub fn parameter(&self, method: u32, at: usize) -> Option<Type> {
        let ctx = self.ctx;
        let formal = *self.parameters(method).get(at)?;
        let kind = self.variable(formal, ctx.kid(formal, "VariableId")?)?;
        Some(self.of_method(method, kind))
    }

    /// The type of a variable: the one written in its declaration, with the dimensions written after the name.
    pub fn variable(&self, declaration: u32, variable: u32) -> Option<Type> {
        let kind = self.written(self.ctx.declared_type(declaration)?)?;
        Some(arrays(kind, self.dimensions(variable)))
    }

    pub fn result(&self, method: u32) -> Option<Type> {
        let mut kids = self.ctx.kids(method).iter();
        let written = kids.find(|kid| self.ctx.type_node(**kid))?;
        Some(self.of_method(method, self.written(*written)?))
    }
}
