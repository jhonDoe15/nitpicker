//! How many parameters the functional interface a method reference stands for takes.
use super::signature;
use super::typer::Ctx;
use super::{MethodRef, Project};
use crate::java::design_facts::ast::{Id, Kind};
use crate::java::design_facts::model::Ty;
use std::collections::HashMap;

const NONE: &str = "Runnable Callable Supplier BooleanSupplier IntSupplier LongSupplier DoubleSupplier";
const ONE: &str = "Consumer Function Predicate UnaryOperator IntFunction IntPredicate IntConsumer IntUnaryOperator \
    LongFunction LongPredicate LongConsumer LongUnaryOperator DoubleFunction DoublePredicate DoubleConsumer \
    DoubleUnaryOperator ToIntFunction ToLongFunction ToDoubleFunction IntToLongFunction IntToDoubleFunction \
    LongToIntFunction LongToDoubleFunction DoubleToIntFunction DoubleToLongFunction";
const TWO: &str = "BiConsumer BiFunction BiPredicate BinaryOperator Comparator IntBinaryOperator LongBinaryOperator \
    DoubleBinaryOperator ToIntBiFunction ToLongBiFunction ToDoubleBiFunction ObjIntConsumer ObjLongConsumer \
    ObjDoubleConsumer";

fn library(name: &str) -> Option<usize> {
    [NONE, ONE, TWO]
        .iter()
        .position(|names| names.split_whitespace().any(|one| one == name))
}

/// Where an expression stands: the nodes around it, the outermost first.
pub(crate) struct Arity<'a, 'p> {
    pub project: &'a Project<'p>,
    pub path: &'a [Id],
    pub ctx: &'a Ctx<'a>,
}

impl Arity<'_, '_> {
    /// The arity wanted of the last node of the path.
    pub(crate) fn of(&self) -> Option<usize> {
        let ast = &self.project.ast;
        let mut at = self.path.len().checked_sub(1)?;
        while at > 0 && matches!(ast.kind(self.path[at - 1]), Kind::Parens(_)) {
            at -= 1;
        }
        let leaf = self.path[at];
        let parent = self.path[at.checked_sub(1)?];
        match ast.kind(parent) {
            Kind::Variable(variable) => self.of_ty(&self.project.ty_of(variable.ty, self.ctx)),
            Kind::Cast(ty, _) => self.of_ty(&self.project.ty_of(Some(*ty), self.ctx)),
            Kind::Assign(variable, _) => self.of_ty(&self.project.type_of(Some(*variable), self.ctx)),
            Kind::Return(_) => self.returned(at),
            Kind::Invoke { arguments, .. } | Kind::NewClass { arguments, .. } => self.argument(parent, arguments, leaf),
            _ => None,
        }
    }

    fn returned(&self, at: usize) -> Option<usize> {
        let ast = &self.project.ast;
        let around = self.path[..at]
            .iter()
            .rev()
            .find(|id| matches!(ast.kind(**id), Kind::Lambda(..) | Kind::Method(_) | Kind::Class(_)))?;
        let own = self.project.method(self.ctx.method?);
        if Some(*around) != own.tree {
            return None;
        }
        self.of_ty(&self.project.ty_of(own.returns, self.ctx))
    }

    fn argument(&self, call: Id, arguments: &[Id], leaf: Id) -> Option<usize> {
        let index = arguments.iter().position(|argument| *argument == leaf)?;
        let target = self.project.resolve(call, self.ctx)?.target;
        let method = self.project.method(target);
        let param = method.params.get(index)?;
        if param.varargs {
            return None;
        }
        self.of_ty(&self.project.declared(param.ty, target.owner, &method.type_vars))
    }

    fn of_ty(&self, ty: &Ty) -> Option<usize> {
        let project = self.project;
        let Some(index) = ty.project() else {
            return match ty {
                Ty::Unknown => None,
                _ => library(ty.raw(&project.types)),
            };
        };
        if !project.types[index].is_interface() || project.incomplete(index) {
            return None;
        }
        let mut abstracts: HashMap<String, usize> = HashMap::new();
        for member in project.chain(index) {
            for at in 0..project.types[member].methods.len() {
                let reference = MethodRef { owner: member, at };
                let method = project.method(reference);
                if method.tree.is_some() && !method.is_static() && method.body(&project.ast).is_none() {
                    let key = format!("{}({}", method.name, signature(project, reference));
                    abstracts.entry(key).or_insert(method.params.len());
                }
            }
        }
        if abstracts.len() == 1 {
            abstracts.into_values().next()
        } else {
            None
        }
    }
}
