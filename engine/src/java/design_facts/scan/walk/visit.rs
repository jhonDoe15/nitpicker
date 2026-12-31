use super::super::add;
use super::super::decisions::Decisions;
use super::Walk;
use crate::java::design_facts::ast::{Id, Kind, Operator};
use crate::java::design_facts::resolve::{Arity, on_self};

impl Walk<'_, '_> {
    pub(super) fn visit(&mut self, id: Id) {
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
                    let decisions = Decisions {
                        project: self.project,
                        ctx: self.ctx,
                    };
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
                let decisions = Decisions {
                    project: self.project,
                    ctx: self.ctx,
                };
                let found = decisions.selection(*selector, cases, ast.at(id).line);
                self.body.decisions.extend(found);
                self.conditioned(*selector);
                self.ctx.push();
                self.all(cases);
                self.ctx.pop();
            }
            Kind::Binary(operator, ..) => self.binary(id, *operator),
            Kind::Try {
                resources,
                block,
                catches,
                finally,
            } => {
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
                let arity = Arity {
                    project: self.project,
                    path: &self.path,
                    ctx: self.ctx,
                }
                .of();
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

    pub(super) fn binary(&mut self, id: Id, operator: Operator) {
        if operator == Operator::Or && !self.consumed.contains(&id) {
            let decisions = Decisions {
                project: self.project,
                ctx: self.ctx,
            };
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
}
