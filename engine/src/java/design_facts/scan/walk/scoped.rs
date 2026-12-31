use super::super::CallFact;
use super::{Walk, hash_order};
use crate::java::design_facts::ast::{Id, Kind};
use crate::java::design_facts::model::Ty;
use std::collections::HashSet;

impl Walk<'_, '_> {
    /// The visits that only open scopes and note changes.
    pub(super) fn scoped(&mut self, id: Id) {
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
            Kind::For {
                init,
                condition,
                update,
                body,
            } => {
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
    pub(super) fn captured_names(&self, class: Id) -> Vec<String> {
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

    pub(super) fn variable(&mut self, id: Id) {
        let variable = self.project.ast.variable(id);
        if let Some(init) = variable.init {
            self.scan(init);
        }
        let ty = match variable.ty {
            None => self.project.type_of(variable.init, self.ctx),
            Some(_) => self.project.ty_of(variable.ty, self.ctx),
        };
        self.ctx.declare(&variable.name, ty);
        self.mutations
            .declared(self.project, self.ctx, &variable.name, variable.init);
    }

    /// The `close` that leaving a `try` with resources calls.
    pub(super) fn closing(&mut self, resource: Id, block: Id) {
        let ast = &self.project.ast;
        let (ty, key) = match ast.kind(resource) {
            Kind::Variable(variable) => match self.ctx.local(&variable.name) {
                Some(local) => (local.ty.clone(), Some(local.key.clone())),
                None => return,
            },
            _ => (
                self.project.type_of(Some(resource), self.ctx),
                self.project.key_of(resource, self.ctx),
            ),
        };
        let close = ty
            .project()
            .and_then(|ty| self.project.find_method(ty, "close", 0).method());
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
}
