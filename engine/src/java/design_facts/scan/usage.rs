//! Which fields a method reads, and what it does with its parameters.
use super::{Body, Read, add};
use crate::java::design_facts::ast::{Id, Kind, Operator, text};
use crate::java::design_facts::model::{FieldRef, MethodRef, Ty};
use crate::java::design_facts::resolve::{Ctx, Project};

struct Object {
    key: String,
    ty: usize,
    param: Option<usize>,
}

struct Member {
    name: String,
    stored: bool,
}

/// One name or member access where the walk stands: `path` ends at it.
pub(super) struct Usage<'a, 'p> {
    pub project: &'a Project<'p>,
    pub body: &'a mut Body,
    pub ctx: &'a Ctx<'a>,
    pub path: &'a [Id],
}

fn is_self(name: &str) -> bool {
    name == "this" || name == "super"
}

/// The node above the one at `at`, and the node below it, past parentheses.
fn around(project: &Project, path: &[Id], mut at: usize) -> Option<(usize, Id, Id)> {
    while at > 0 && matches!(project.ast.kind(path[at - 1]), Kind::Parens(_)) {
        at -= 1;
    }
    let parent = at.checked_sub(1)?;
    Some((parent, path[at], path[parent]))
}

impl Usage<'_, '_> {
    fn called(&self, at: usize) -> bool {
        let Some(parent) = at.checked_sub(1) else {
            return false;
        };
        matches!(self.project.ast.kind(self.path[parent]), Kind::Invoke { select, .. } if *select == self.path[at])
    }

    pub(super) fn identifier(&mut self, name: &str) {
        let at = self.path.len() - 1;
        if self.ctx.class_depth > 0 || is_self(name) || self.called(at) {
            return;
        }
        match self.ctx.local(name) {
            None => self.bare_field(name),
            Some(local) => {
                if let Some(param) = local.param {
                    self.parameter(param);
                }
            }
        }
    }

    fn bare_field(&mut self, name: &str) {
        if let Some(field) = self.project.bare_field(name, self.ctx.owner)
            && field.owner == self.ctx.owner
            && !self.project.types[field.owner].fields[field.at].is_static
        {
            add(&mut self.body.own_fields, name.to_string());
        }
    }

    fn parameter(&mut self, param: usize) {
        let Some(one) = self.body.uses.get_mut(&param) else {
            return;
        };
        if self.ctx.closures > 0 {
            one.opaque = true;
            return;
        }
        let ast = &self.project.ast;
        let Some((_, child, parent)) = around(self.project, self.path, self.path.len() - 1) else {
            return;
        };
        match ast.kind(parent) {
            Kind::Invoke { arguments, .. } | Kind::NewClass { arguments, .. } => {
                let position = arguments.iter().position(|argument| *argument == child);
                let target = self.project.resolve(parent, self.ctx).map(|found| found.target);
                match (target, position) {
                    (Some(target), Some(position)) if position < self.project.method(target).fixed_count() => {
                        one.forwards.push((target, position));
                    }
                    _ => one.opaque = true,
                }
            }
            Kind::Select(..) | Kind::InstanceOf(..) | Kind::Try { .. } => {}
            Kind::Binary(Operator::Equal | Operator::NotEqual, ..) => {}
            _ => one.opaque = true,
        }
    }

    pub(super) fn member(&mut self, base: Id, name: &str) {
        if self.ctx.class_depth > 0 {
            return;
        }
        let base = self.project.ast.unparen(base);
        if text::is_this(&self.project.ast, base) {
            self.own_field(name);
        }
        if let Some(object) = self.value_of(base) {
            self.read(object, name);
        }
    }

    fn own_field(&mut self, name: &str) {
        let info = &self.project.types[self.ctx.owner];
        if info.field(name).is_some_and(|field| !info.fields[field].is_static) {
            add(&mut self.body.own_fields, name.to_string());
        }
    }

    fn read(&mut self, object: Object, name: &str) {
        let at = self.path.len() - 1;
        let member = self.member_of(object.ty, name, at);
        if let Some(param) = object.param
            && self.project.types[object.ty].is_asked()
            && let Some(one) = self.body.uses.get_mut(&param)
        {
            add(&mut one.fields, member.name.clone());
            one.opaque |= self.ctx.closures > 0;
        }
        if !self.project.types[object.ty].is_shaped() || self.written(at) {
            return;
        }
        let line = self.project.ast.at(self.path[at]).line;
        let index = self
            .body
            .reads
            .iter()
            .position(|(key, _)| *key == object.key)
            .unwrap_or_else(|| {
                let read = Read {
                    ty: object.ty,
                    line,
                    fields: Vec::new(),
                    decided: Vec::new(),
                };
                self.body.reads.push((object.key.clone(), read));
                self.body.reads.len() - 1
            });
        let read = &mut self.body.reads[index].1;
        add(&mut read.fields, member.name.clone());
        if self.ctx.conditions > 0 && member.stored {
            add(&mut read.decided, member.name);
        }
    }

    /// Whether the member access at `at` is assigned to.
    fn written(&self, at: usize) -> bool {
        let Some(parent) = at.checked_sub(1) else {
            return false;
        };
        match self.project.ast.kind(self.path[parent]) {
            Kind::Assign(variable, _) | Kind::Compound(variable, _) => *variable == self.path[at],
            Kind::Unary { step, .. } => *step,
            _ => false,
        }
    }

    /// The field a member access reads: the one named, or the one that the method called only returns.
    fn member_of(&self, ty: usize, name: &str, at: usize) -> Member {
        if !self.called(at) {
            return Member {
                name: name.to_string(),
                stored: self.holds_state(ty, name, at),
            };
        }
        let asked = Member {
            name: name.to_string(),
            stored: false,
        };
        let Some(target) = self
            .project
            .resolve(self.path[at - 1], self.ctx)
            .map(|found| found.target)
        else {
            return asked;
        };
        match self.returned_field(target) {
            Some(stored) => {
                let state = self.holds_state(target.owner, &stored, at - 1);
                Member {
                    name: stored,
                    stored: state,
                }
            }
            None => asked,
        }
    }

    fn holds_state(&self, ty: usize, name: &str, at: usize) -> bool {
        let Some(field) = self.project.field(ty, name) else {
            return false;
        };
        !self.is_static(field) && !(self.asks_object(at) && self.project.is_collaborator(field))
    }

    fn is_static(&self, field: FieldRef) -> bool {
        self.project.types[field.owner].fields[field.at].is_static
    }

    /// Whether the value read at `at` is only the receiver of a call other than `equals`.
    fn asks_object(&self, at: usize) -> bool {
        let ast = &self.project.ast;
        let Some((parent, _, select)) = around(self.project, self.path, at) else {
            return false;
        };
        let Kind::Select(_, name) = ast.kind(select) else {
            return false;
        };
        let Some(call) = parent.checked_sub(1) else {
            return false;
        };
        name != "equals"
            && matches!(ast.kind(self.path[call]), Kind::Invoke { select: called, .. } if *called == select)
    }

    fn returned_field(&self, target: MethodRef) -> Option<String> {
        let method = self.project.method(target);
        if method.accessor_field.is_some() {
            return method.accessor_field.clone();
        }
        if method.is_static() || !method.params.is_empty() {
            return None;
        }
        let returned = text::returned_name(&self.project.ast, method.body(&self.project.ast))?;
        let field = self.project.field(target.owner, &returned)?;
        (!self.is_static(field)).then_some(returned)
    }

    fn value_of(&self, base: Id) -> Option<Object> {
        let ast = &self.project.ast;
        match ast.kind(base) {
            Kind::Identifier(name) => self.identifier_value(name),
            Kind::Select(object, name) if text::is_this(ast, ast.unparen(*object)) => {
                self.field_value(self.project.field(self.ctx.owner, name)?)
            }
            _ => None,
        }
    }

    fn identifier_value(&self, name: &str) -> Option<Object> {
        if is_self(name) {
            return None;
        }
        if let Some(local) = self.ctx.local(name) {
            let Ty::Project(ty) = local.ty else { return None };
            return Some(Object {
                key: local.key.clone(),
                ty,
                param: local.param,
            });
        }
        self.field_value(self.project.bare_field(name, self.ctx.owner)?)
    }

    fn field_value(&self, field: FieldRef) -> Option<Object> {
        let ty = self.project.field_type(Some(field)).project()?;
        Some(Object {
            key: format!("this.{}", self.project.field_name(field)),
            ty,
            param: None,
        })
    }

    /// The variables that a class declared in the method may use.
    pub(super) fn captured(&mut self, names: &[String]) {
        for name in names {
            match self.ctx.local(name) {
                Some(local) => {
                    if let Some(one) = local.param.and_then(|param| self.body.uses.get_mut(&param)) {
                        one.opaque = true;
                    }
                }
                None => self.own_field(name),
            }
        }
    }
}
