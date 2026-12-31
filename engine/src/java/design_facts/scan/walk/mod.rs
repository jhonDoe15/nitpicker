//! The walk of a method body, in the order javac's `TreeScanner` visits it.
mod scoped;
mod visit;

use super::flow::{Branches, Statements};
use super::mutations::Mutations;
use super::usage::Usage;
use super::{Body, CallFact, add};
use crate::java::design_facts::ast::{Id, Kind};
use crate::java::design_facts::model::MethodRef;
use crate::java::design_facts::resolve::{Ctx, Project};
use std::collections::HashSet;

struct Walk<'a, 'p> {
    project: &'a Project<'p>,
    body: &'a mut Body,
    ctx: &'a mut Ctx<'p>,
    /// The nodes from the types around the method down to the one visited.
    path: Vec<Id>,
    mutations: Mutations,
    branches: Branches,
    statements: Statements,
    chain_tails: HashSet<Id>,
    consumed: HashSet<Id>,
    finally_depths: Vec<usize>,
}

/// Fills `body` with what the block of the method `tree` does.
pub(crate) fn scan<'a, 'p: 'a>(
    project: &'a Project<'p>,
    body: &'a mut Body,
    ctx: &'a mut Ctx<'p>,
    tree: Id,
    block: Id,
) {
    let mut path = Vec::new();
    let mut owner = Some(ctx.owner);
    while let Some(index) = owner {
        path.push(project.types[index].tree);
        owner = project.types[index].outer;
    }
    path.reverse();
    path.push(tree);
    let mut walk = Walk {
        project,
        body,
        ctx,
        path,
        mutations: Mutations::new(&project.ast, block),
        branches: Branches::new(&project.ast, block),
        statements: Statements::default(),
        chain_tails: HashSet::new(),
        consumed: HashSet::new(),
        finally_depths: Vec::new(),
    };
    walk.scan(block);
    walk.body.calls.sort_by_key(|call| call.position);
}

/// The order in which a Java `HashSet` of these strings, added as listed, gives them.
pub(super) fn hash_order(mut names: Vec<String>) -> Vec<String> {
    let mut capacity = 16;
    while names.len() > capacity / 4 * 3 {
        capacity *= 2;
    }
    names.sort_by_cached_key(|name| {
        let hash = name
            .encode_utf16()
            .fold(0u32, |hash, unit| hash.wrapping_mul(31).wrapping_add(u32::from(unit)));
        (hash ^ (hash >> 16)) as usize & (capacity - 1)
    });
    names
}

impl Walk<'_, '_> {
    pub(super) fn scan(&mut self, id: Id) {
        self.path.push(id);
        self.visit(id);
        self.path.pop();
    }

    pub(super) fn all(&mut self, ids: &[Id]) {
        for id in ids {
            self.scan(*id);
        }
    }

    pub(super) fn children(&mut self, id: Id) {
        let children = self.project.ast.child_list(id);
        self.all(&children);
    }

    pub(super) fn conditioned(&mut self, condition: Id) {
        self.ctx.conditions += 1;
        self.scan(condition);
        self.ctx.conditions -= 1;
    }

    pub(super) fn declare(&mut self, variable: Id) {
        let written = self.project.ast.variable(variable);
        let ty = self.project.ty_of(written.ty, self.ctx);
        self.ctx.declare(&written.name, ty);
    }

    pub(super) fn assigned(&mut self, variable: Id) {
        self.mutations
            .assigned(self.project, self.ctx, &mut self.body.calls, variable);
    }

    pub(super) fn usage(&mut self) -> Usage<'_, '_> {
        Usage {
            project: self.project,
            body: self.body,
            ctx: self.ctx,
            path: &self.path,
        }
    }

    pub(super) fn record(
        &mut self,
        tree: Id,
        target: MethodRef,
        receiver: Option<String>,
        position: usize,
        line: usize,
    ) {
        let mut fact = CallFact {
            target,
            line,
            receiver,
            cleanup: self.finally_depths.last() == Some(&self.ctx.closures),
            position,
            branch: self.branches.of(&self.project.ast, &self.path),
            statement: self.statements.place_of(tree),
            mutation: None,
        };
        self.mutations.register(tree, &mut fact, self.body.calls.len());
        self.body.calls.push(fact);
    }

    /// The methods of the constant table that a name reads.
    pub(super) fn table(&mut self, id: Id) {
        for target in self.project.table(self.project.field_ref(id, self.ctx)) {
            add(&mut self.body.references, target);
        }
    }

    /// The field of this object that a returned expression is.
    pub(super) fn returned(&self, expression: Id) -> Option<String> {
        let ast = &self.project.ast;
        let e = ast.unwrap(expression);
        if let Kind::Conditional(_, yes, no) = ast.kind(e) {
            return self.returned(*yes).or_else(|| self.returned(*no));
        }
        let field = self.project.field_ref(e, self.ctx)?;
        let own = field.owner == self.ctx.owner && !self.project.types[field.owner].fields[field.at].is_static;
        (own && matches!(ast.kind(e), Kind::Identifier(_) | Kind::Select(..)))
            .then(|| self.project.field_name(field).to_string())
    }
}
