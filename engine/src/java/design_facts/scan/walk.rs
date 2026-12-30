//! `scan/ScopeScanner.java` and `scan/BodyScanner.java`: the walk of a method body, in the order javac's scanner
//! visits it.
use super::decisions::Decisions;
use super::flow::{Branches, Statements};
use super::mutations::Mutations;
use super::usage::Usage;
use super::{Body, CallFact, add};
use crate::java::design_facts::ast::{Id, Kind, Operator};
use crate::java::design_facts::model::{MethodRef, Ty};
use crate::java::design_facts::resolve::{Arity, Ctx, Project, on_self};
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
pub(crate) fn scan<'a, 'p: 'a>(project: &'a Project<'p>, body: &'a mut Body, ctx: &'a mut Ctx<'p>, tree: Id, block: Id) {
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
fn hash_order(mut names: Vec<String>) -> Vec<String> {
    let mut capacity = 16;
    while names.len() > capacity / 4 * 3 {
        capacity *= 2;
    }
    names.sort_by_cached_key(|name| {
        let hash = name.encode_utf16().fold(0u32, |hash, unit| hash.wrapping_mul(31).wrapping_add(u32::from(unit)));
        (hash ^ (hash >> 16)) as usize & (capacity - 1)
    });
    names
}

impl Walk<'_, '_> {
    fn scan(&mut self, id: Id) {
        self.path.push(id);
        self.visit(id);
        self.path.pop();
    }

    fn all(&mut self, ids: &[Id]) {
        for id in ids {
            self.scan(*id);
        }
    }

    fn children(&mut self, id: Id) {
        let children = self.project.ast.child_list(id);
        self.all(&children);
    }

    fn conditioned(&mut self, condition: Id) {
        self.ctx.conditions += 1;
        self.scan(condition);
        self.ctx.conditions -= 1;
    }

    fn declare(&mut self, variable: Id) {
        let written = self.project.ast.variable(variable);
        let ty = self.project.ty_of(written.ty, self.ctx);
        self.ctx.declare(&written.name, ty);
    }

    fn assigned(&mut self, variable: Id) {
        self.mutations.assigned(self.project, self.ctx, &mut self.body.calls, variable);
    }

    fn usage(&mut self) -> Usage<'_, '_> {
        Usage { project: self.project, body: self.body, ctx: self.ctx, path: &self.path }
    }

    fn visit(&mut self, id: Id) {
        let ast = &self.project.ast;
        match ast.kind(id) {
            Kind::Block(statements) => {
                self.statements.enter(ast, id, statements);
                self.ctx.push();
                self.children(id);
                self.ctx.pop();
            }
            Kind::Case { rule, body, .. } => {
                if !rule {
                    self.statements.enter(ast, id, body);
                }
                self.children(id);
            }
            Kind::Variable(_) => self.variable(id),
            Kind::If(condition, then, otherwise) => {
                if !self.chain_tails.contains(&id) {
                    let decisions = Decisions { project: self.project, ctx: self.ctx };
                    let found = decisions.chain(id, &mut self.chain_tails, &mut self.consumed);
                    self.body.decisions.extend(found);
                }
                self.conditioned(*condition);
                self.scan(*then);
                if let Some(otherwise) = otherwise {
                    self.scan(*otherwise);
                }
            }
            Kind::Switch(selector, cases) => {
                let decisions = Decisions { project: self.project, ctx: self.ctx };
                let found = decisions.selection(*selector, cases, ast.at(id).line);
                self.body.decisions.extend(found);
                self.conditioned(*selector);
                self.ctx.push();
                self.all(cases);
                self.ctx.pop();
            }
            Kind::Binary(operator, ..) => self.binary(id, *operator),
            Kind::Try { resources, block, catches, finally } => {
                self.ctx.push();
                for resource in resources {
                    self.scan(*resource);
                    self.closing(*resource, *block);
                }
                self.scan(*block);
                self.ctx.pop();
                self.all(catches);
                if let Some(finally) = finally {
                    self.finally_depths.push(self.ctx.closures);
                    self.scan(*finally);
                    self.finally_depths.pop();
                }
            }
            Kind::Return(value) => {
                self.children(id);
                if let Some(value) = value
                    && self.ctx.closures == 0
                    && self.body.returns_field.is_none()
                {
                    self.body.returns_field = self.returned(*value);
                }
            }
            Kind::Invoke { select, at, line, .. } => {
                let own = self.ctx.class_depth > 0 && on_self(ast, *select);
                if let Some(found) = (!own).then(|| self.project.resolve(id, self.ctx)).flatten() {
                    self.record(id, found.target, found.receiver, *at, *line);
                }
                self.mutations.invoked(self.project, self.ctx, &mut self.body.calls, id);
                self.children(id);
            }
            Kind::NewClass { .. } => {
                if let Some(found) = self.project.resolve(id, self.ctx) {
                    let (at, line) = (ast.at(id).start, ast.at(id).line);
                    self.record(id, found.target, found.receiver, at, line);
                }
                self.children(id);
            }
            Kind::MemberReference { .. } => {
                let arity = Arity { project: self.project, path: &self.path, ctx: self.ctx }.of();
                if let Some(target) = self.project.reference(id, self.ctx, arity) {
                    add(&mut self.body.references, target);
                }
                self.children(id);
            }
            Kind::Identifier(name) => {
                self.usage().identifier(name);
                self.table(id);
            }
            Kind::Select(base, name) => {
                self.usage().member(*base, name);
                self.table(id);
                self.children(id);
            }
            _ => self.scoped(id),
        }
    }

    /// The visits that only open scopes and note changes: `ScopeScanner`.
    fn scoped(&mut self, id: Id) {
        let ast = &self.project.ast;
        match ast.kind(id) {
            Kind::Class(class) => {
                let names = hash_order(self.captured_names(id));
                self.usage().captured(&names);
                self.ctx.class_depth += 1;
                self.ctx.closures += 1;
                self.ctx.push();
                self.all(&class.members);
                self.ctx.pop();
                self.ctx.closures -= 1;
                self.ctx.class_depth -= 1;
            }
            Kind::Method(_) => {
                self.ctx.push();
                self.children(id);
                self.ctx.pop();
            }
            Kind::Assign(variable, _) | Kind::Compound(variable, _) => {
                self.assigned(*variable);
                self.children(id);
            }
            Kind::Unary { step, operand, .. } => {
                if *step {
                    self.assigned(*operand);
                }
                self.children(id);
            }
            Kind::BindingPattern(variable) => self.declare(*variable),
            Kind::For { init, condition, update, body } => {
                self.ctx.push();
                self.all(init);
                if let Some(condition) = condition {
                    self.conditioned(*condition);
                }
                self.all(update);
                self.scan(*body);
                self.ctx.pop();
            }
            Kind::ForEach(variable, expression, body) => {
                self.scan(*expression);
                self.ctx.push();
                self.declare(*variable);
                self.scan(*body);
                self.ctx.pop();
            }
            Kind::Catch(parameter, block) => {
                self.ctx.push();
                self.ctx.declare(&ast.variable(*parameter).name, Ty::Unknown);
                self.scan(*block);
                self.ctx.pop();
            }
            Kind::Lambda(params, body) => {
                self.ctx.closures += 1;
                self.ctx.push();
                for parameter in params {
                    self.declare(*parameter);
                }
                self.scan(*body);
                self.ctx.pop();
                self.ctx.closures -= 1;
            }
            Kind::While(condition, body) => {
                self.conditioned(*condition);
                self.scan(*body);
            }
            Kind::DoWhile(body, condition) => {
                self.scan(*body);
                self.conditioned(*condition);
            }
            Kind::Conditional(condition, yes, no) => {
                self.conditioned(*condition);
                self.scan(*yes);
                self.scan(*no);
            }
            _ => self.children(id),
        }
    }

    /// Every name a class mentions.
    fn captured_names(&self, class: Id) -> Vec<String> {
        let mut names = Vec::new();
        let mut seen = HashSet::new();
        let mut work = vec![class];
        while let Some(id) = work.pop() {
            if let Kind::Identifier(name) | Kind::Select(_, name) = self.project.ast.kind(id)
                && seen.insert(name.clone())
            {
                names.push(name.clone());
            }
            let mut children = self.project.ast.child_list(id);
            children.reverse();
            work.extend(children);
        }
        names
    }

    fn variable(&mut self, id: Id) {
        let variable = self.project.ast.variable(id);
        if let Some(init) = variable.init {
            self.scan(init);
        }
        let ty = match variable.ty {
            None => self.project.type_of(variable.init, self.ctx),
            Some(_) => self.project.ty_of(variable.ty, self.ctx),
        };
        self.ctx.declare(&variable.name, ty);
        self.mutations.declared(self.project, self.ctx, &variable.name, variable.init);
    }

    fn binary(&mut self, id: Id, operator: Operator) {
        if operator == Operator::Or && !self.consumed.contains(&id) {
            let decisions = Decisions { project: self.project, ctx: self.ctx };
            let found = decisions.disjunction(id, &mut self.consumed);
            self.body.decisions.extend(found);
        }
        if matches!(operator, Operator::Or | Operator::And) {
            self.ctx.conditions += 1;
            self.children(id);
            self.ctx.conditions -= 1;
        } else {
            self.children(id);
        }
    }

    /// The `close` that leaving a `try` with resources calls.
    fn closing(&mut self, resource: Id, block: Id) {
        let ast = &self.project.ast;
        let (ty, key) = match ast.kind(resource) {
            Kind::Variable(variable) => match self.ctx.local(&variable.name) {
                Some(local) => (local.ty.clone(), Some(local.key.clone())),
                None => return,
            },
            _ => (self.project.type_of(Some(resource), self.ctx), self.project.key_of(resource, self.ctx)),
        };
        let close = ty.project().and_then(|ty| self.project.find_method(ty, "close", 0).method());
        if let Some(target) = close {
            let branch = self.branches.of(ast, &self.path);
            self.body.calls.push(CallFact {
                target,
                line: ast.at(resource).line,
                receiver: key,
                cleanup: true,
                position: ast.at(block).end,
                branch,
                statement: None,
                mutation: None,
            });
        }
    }

    fn record(&mut self, tree: Id, target: MethodRef, receiver: Option<String>, position: usize, line: usize) {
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
    fn table(&mut self, id: Id) {
        for target in self.project.table(self.project.field_ref(id, self.ctx)) {
            add(&mut self.body.references, target);
        }
    }

    /// The field of this object that a returned expression is.
    fn returned(&self, expression: Id) -> Option<String> {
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
