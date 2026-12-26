//! PMD's `ReachingDefsVisitor` for type declarations, initializers and constructors.
mod expressions;

use super::span::{Pass, SpanId};
use super::{Special, Sym};
use crate::java::pmd::coded::ctx::TYPE_DECLARATIONS;
use std::rc::Rc;

const BODY_DECLARATIONS: &[&str] = &[
    "MethodDeclaration",
    "ConstructorDeclaration",
    "CompactConstructorDeclaration",
    "FieldDeclaration",
    "Initializer",
    "EnumConstant",
    "ExplicitConstructorInvocation",
];

impl Pass<'_, '_, '_, '_> {
    fn body_declarations(&self, class: u32) -> Vec<u32> {
        let ctx = self.ctx;
        let body = ctx
            .kids(class)
            .iter()
            .copied()
            .find(|kid| ctx.name(*kid).ends_with("Body"));
        body.map_or_default(|body| ctx.kids(body).to_vec())
    }

    /// The fields a class declares, each with whether it is static.
    pub fn declared_fields(&mut self, class: u32) -> Rc<Vec<(u32, bool)>> {
        if let Some(known) = self.fields.get(&class) {
            return known.clone();
        }
        let ctx = self.ctx;
        let mut fields = Vec::new();
        if let Some(components) = ctx.kid(class, "RecordComponentList") {
            for component in ctx.kids_named(components, "RecordComponent") {
                fields.extend(ctx.kid(component, "VariableId"));
            }
        }
        for member in self.body_declarations(class) {
            match ctx.name(member) {
                "FieldDeclaration" => fields.extend(
                    ctx.kids_named(member, "VariableDeclarator")
                        .filter_map(|at| ctx.kid(at, "VariableId")),
                ),
                "EnumConstant" => fields.extend(ctx.kid(member, "VariableId")),
                _ => {}
            }
        }
        let fields: Rc<Vec<(u32, bool)>> = Rc::new(
            fields
                .into_iter()
                .map(|field| (field, super::field_static(ctx, super::plain(field))))
                .collect(),
        );
        self.fields.insert(class, fields.clone());
        fields
    }

    pub fn type_declaration(&mut self, node: u32, data: SpanId) -> SpanId {
        let ctx = self.ctx;
        let saved = (self.class, self.in_static);
        self.class = node;
        self.initializers(node, data);
        for declaration in self.body_declarations(node) {
            if ctx.is(declaration, "MethodDeclaration") && ctx.kid(declaration, "Block").is_some() {
                let span = self.fork_capturing_non_local(data);
                let in_static = ctx.has_modifier(declaration, "static");
                self.declare_special(span, node, in_static);
                self.in_static = in_static;
                let end = self.visit(declaration, span);
                self.use_all_self_fields(end, in_static, node);
            } else if TYPE_DECLARATIONS.contains(&ctx.name(declaration)) {
                let span = self.fork_empty_non_local(data);
                self.type_declaration(declaration, span);
            }
        }
        (self.class, self.in_static) = saved;
        data
    }

    fn initializers(&mut self, class: u32, before: SpanId) {
        let ctx = self.ctx;
        let mut static_init = self.fork_empty_non_local(before);
        let (mut constructors, mut headers) = (Vec::new(), Vec::new());
        for declaration in self.body_declarations(class) {
            let fixed = match ctx.name(declaration) {
                "EnumConstant" => true,
                "FieldDeclaration" => ctx.has_modifier(declaration, "static"),
                "Initializer" => ctx.flag(declaration, "Static"),
                "ConstructorDeclaration" | "CompactConstructorDeclaration" => {
                    constructors.push(declaration);
                    continue;
                }
                _ => continue,
            };
            if fixed {
                self.in_static = true;
                static_init = self.visit(declaration, static_init);
            } else {
                headers.push(declaration);
            }
        }
        self.use_all_self_fields(static_init, true, class);
        let capture = self.fork_capturing_non_local(before);
        let mut header = self.absorb(capture, Some(static_init));
        self.declare_special(header, class, true);
        self.in_static = false;
        for declaration in headers {
            header = self.visit(declaration, header);
        }
        let mut end = constructors.is_empty().then_some(header);
        for constructor in constructors {
            let body = self.fork_capturing_non_local(header);
            self.declare_special(body, class, true);
            self.in_static = false;
            let state = self.visit(constructor, body);
            end = Some(match end {
                None => state,
                Some(end) => self.absorb(end, Some(state)),
            });
        }
        if let Some(end) = end {
            self.use_all_self_fields(end, false, class);
        }
    }

    pub fn use_all_self_fields(&mut self, state: SpanId, in_static: bool, class: u32) {
        for &(field, fixed) in self.declared_fields(class).iter() {
            let sym = super::plain(field);
            if !in_static || fixed {
                self.assign_out_of_scope(state, sym, class, Special::InitialField);
            }
        }
    }

    fn declare_special(&mut self, span: SpanId, class: u32, only_static: bool) {
        for &(field, fixed) in self.declared_fields(class).iter() {
            let sym = super::plain(field);
            if !only_static || fixed {
                self.assign(span, sym, field, Some(Special::InitialField));
            }
        }
    }

    fn assign_out_of_scope(&mut self, state: SpanId, var: Sym, escaping: u32, kind: Special) {
        if !self.spans[state].table.contains_key(&var) {
            return;
        }
        self.use_var(state, var, None);
        self.assign(state, var, escaping, Some(kind));
    }

    pub fn record_this_leak(&mut self, state: SpanId, escaping: u32) {
        for &(field, fixed) in self.declared_fields(self.class).iter() {
            let sym = super::plain(field);
            if !fixed {
                self.assign_out_of_scope(state, sym, escaping, Special::UnknownCall);
            }
        }
    }

    /// PMD's `JavaAstUtils.isInStaticCtx`.
    pub fn in_static_context(&self, node: u32) -> bool {
        let ctx = self.ctx;
        let found = std::iter::once(node)
            .chain(ctx.ancestors(node))
            .find(|at| BODY_DECLARATIONS.contains(&ctx.name(*at)) || TYPE_DECLARATIONS.contains(&ctx.name(*at)));
        found.is_some_and(|at| match ctx.name(at) {
            "MethodDeclaration" | "FieldDeclaration" => ctx.has_modifier(at, "static"),
            "Initializer" => ctx.flag(at, "Static"),
            "EnumConstant" | "ExplicitConstructorInvocation" => true,
            _ => false,
        })
    }
}
