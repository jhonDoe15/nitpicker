//! PMD's `ReachingDefsVisitor` for the expressions that assign, read or let `this` escape.
use super::super::span::{Pass, SpanId};
use super::super::sym_of;
use super::super::{
    Sym, field_static, formal, initializer, is_field, is_foreach_variable, is_local_variable, plain, pure,
};

impl Pass<'_, '_, '_, '_> {
    pub fn expression(&mut self, node: u32, data: SpanId) -> SpanId {
        let ctx = self.ctx;
        match ctx.name(node) {
            "FormalParameter" | "CatchParameter" => {
                if let Some(variable) = ctx.kid(node, "VariableId") {
                    self.declare_blank(data, variable);
                }
                data
            }
            "VariableDeclarator" => {
                self.declarator(node, data);
                data
            }
            "CompactConstructorDeclaration" => self.compact_constructor(node, data),
            "UnaryExpression" => {
                let operand = ctx.nth(node, 0);
                let data = self.visit_opt(operand, data);
                if !pure(ctx, node) {
                    self.assignment(operand, node, true, data);
                }
                data
            }
            "AssignmentExpression" => self.assignment_expression(node, data),
            "VariableAccess" => {
                self.read(node, data);
                data
            }
            "FieldAccess" => {
                let data = self.visit_opt(ctx.nth(node, 0), data);
                self.read(node, data);
                data
            }
            "ThisExpression" | "MethodCall" | "ConstructorCall" | "ArrayAllocation" => {
                self.creation_or_call(node, data)
            }
            _ => self.children(node, data),
        }
    }

    fn creation_or_call(&mut self, node: u32, data: SpanId) -> SpanId {
        let ctx = self.ctx;
        match ctx.name(node) {
            "ThisExpression" => {
                let parent = ctx.parent(node).map(|parent| ctx.name(parent));
                if !self.in_static && !matches!(parent, Some("FieldAccess" | "SynchronizedStatement")) {
                    self.record_this_leak(data, node);
                }
                data
            }
            "MethodCall" => {
                if !self.in_static && self.call_on_this(node) {
                    self.record_this_leak(data, node);
                }
                self.invocation(node, data)
            }
            "ConstructorCall" => {
                let data = self.invocation(node, data);
                self.visit_opt(ctx.kid(node, "AnonymousClassDeclaration"), data);
                data
            }
            _ => {
                let data = self.visit_opt(ctx.kid(node, "ArrayInitializer"), data);
                let kind = ctx.kid(node, "ArrayType");
                let dimensions = kind.and_then(|kind| ctx.kid(kind, "ArrayDimensions"));
                let data = self.visit_opt(dimensions, data);
                self.abrupt_by_throw(data, true);
                data
            }
        }
    }

    fn declarator(&mut self, node: u32, data: SpanId) {
        let ctx = self.ctx;
        let Some(variable) = ctx.kid(node, "VariableId") else {
            return;
        };
        if let Some(value) = initializer(ctx, variable) {
            self.visit(value, data);
            self.assign(data, plain(variable), value, None);
        } else if !is_local_variable(ctx, variable) || is_foreach_variable(ctx, variable) {
            self.declare_blank(data, variable);
        }
    }

    fn compact_constructor(&mut self, node: u32, data: SpanId) -> SpanId {
        let ctx = self.ctx;
        let record = ctx.enclosing(node, &["RecordDeclaration"]);
        let list = record.and_then(|record| ctx.kid(record, "RecordComponentList"));
        let components: Vec<u32> = list.map_or_default(|list| {
            ctx.kids_named(list, "RecordComponent")
                .filter_map(|at| ctx.kid(at, "VariableId"))
                .collect()
        });
        for component in &components {
            self.assign(data, formal(*component), *component, None);
        }
        let data = self.children(node, data);
        for component in components {
            self.use_var(data, formal(component), None);
        }
        data
    }

    fn assignment_expression(&mut self, node: u32, data: SpanId) -> SpanId {
        let ctx = self.ctx;
        let (target, value) = (ctx.nth(node, 0), ctx.nth(node, 1));
        let data = self.visit_opt(value, data);
        let data = self.visit_opt(target, data);
        if let Some(value) = value {
            let is_compound = ctx.text(node, "Operator") != "=";
            self.assignment(target, value, is_compound, data);
        }
        data
    }

    fn read(&mut self, access: u32, data: SpanId) {
        if self.ctx.text(access, "AccessType") != "READ" {
            return;
        }
        if let Some(sym) = sym_of(self.ctx, access) {
            self.use_var(data, sym, Some(access));
        }
    }

    fn invocation(&mut self, call: u32, data: SpanId) -> SpanId {
        let ctx = self.ctx;
        let qualifier = ctx.nth(call, 0).filter(|first| ctx.is_expression(*first));
        let data = self.visit_opt(qualifier, data);
        let data = self.visit_opt(ctx.kid(call, "ArgumentList"), data);
        self.abrupt_by_throw(data, true);
        data
    }

    /// PMD's `isCallOnThisInstance` is not NO.
    fn call_on_this(&self, call: u32) -> bool {
        let ctx = self.ctx;
        if let Some(qualifier) = ctx.qualifier(call) {
            return matches!(ctx.name(qualifier), "ThisExpression" | "SuperExpression")
                && ctx.kids(qualifier).is_empty();
        }
        let Some((resolved, _)) = ctx.resolved(call) else {
            return true;
        };
        let own = ctx
            .enclosing_type(call)
            .and_then(|owner| ctx.class_name(owner))
            .unwrap_or_default();
        !resolved.method.is_static && resolved.declaring.replace('$', ".") == own.replace('$', ".")
    }

    fn assignment(&mut self, target: Option<u32>, value: u32, use_before: bool, state: SpanId) {
        let ctx = self.ctx;
        let Some(target) = target.filter(|target| matches!(ctx.name(*target), "VariableAccess" | "FieldAccess")) else {
            return;
        };
        let Some(var) = sym_of(ctx, target) else { return };
        if is_field(ctx, var) && !self.relevant_field(target, var) {
            return;
        }
        if use_before {
            self.use_var(state, var, Some(target));
        }
        let old = self.assign(state, var, value, None);
        self.update_reaching(target, var, old.as_ref());
    }

    fn relevant_field(&self, lhs: u32, var: Sym) -> bool {
        let ctx = self.ctx;
        let declaring = ctx.enclosing_type(var.node());
        let fixed = field_static(ctx, var);
        let this_access = !fixed
            && declaring == ctx.enclosing_type(lhs)
            && (ctx.is(lhs, "VariableAccess")
                || ctx
                    .nth(lhs, 0)
                    .is_some_and(|on| ctx.is(on, "ThisExpression") && ctx.kids(on).is_empty()));
        (!self.in_static && this_access) || (fixed && declaring == Some(self.class))
    }
}
