//! How far an expression is from the object that a method belongs to.
use super::related::Shapes;
use crate::java::pmd::coded::ctx::Ctx;
use crate::java::pmd::coded::design::paths::{getter_call, other_operand};
use crate::java::types::expr::Call;
use crate::java::types::model::Type;
use std::collections::HashMap;

/// `this`, and what is not known.
const TRUSTED: i64 = 0;
/// Fields of the class, parameters and what construction methods give.
const ACCESSIBLE: i64 = 1;
/// The degree of an expression while it is worked out.
const OPEN: i64 = -1;

const TEXTS: &[&str] = &["java.lang.String", "java.lang.StringBuilder", "java.lang.StringBuffer"];
const CONTAINERS: &[&str] = &[
    "java.util.stream.Stream",
    "java.lang.Class",
    "org.w3c.dom.NodeList",
    "org.w3c.dom.NamedNodeMap",
];

pub struct Degrees<'c, 'm, 'a, 't> {
    pub ctx: &'c Ctx<'m, 'a, 't>,
    known: HashMap<u32, i64>,
    shapes: Shapes<'c, 'm, 'a, 't>,
}

fn is_unqualified_instance(ctx: &Ctx, expression: u32) -> bool {
    matches!(ctx.name(expression), "ThisExpression" | "SuperExpression") && ctx.kids(expression).is_empty()
}

fn is_named(ctx: &Ctx, expression: u32, fits: impl Fn(&str) -> bool) -> bool {
    matches!(ctx.name(expression), "VariableAccess" | "FieldAccess") && fits(&ctx.text(expression, "Name"))
}

/// The class of a value, unless PMD sees a type variable.
fn class_of(ctx: &Ctx, expression: u32) -> Option<String> {
    match ctx.type_of(expression)? {
        Type::Class(name, _) if !ctx.machine.bound_typed(expression) => Some(name),
        _ => None,
    }
}

fn has_class_ending(ctx: &Ctx, expression: u32, ending: &str) -> bool {
    class_of(ctx, expression).is_some_and(|name| name.rsplit('.').next().unwrap_or(&name).ends_with(ending))
}

fn is_factory(ctx: &Ctx, expression: u32) -> bool {
    has_class_ending(ctx, expression, "Factory")
        || is_named(ctx, expression, |name| name.ends_with("Factory") || name == "factory")
}

/// Text, numbers and what is only compared with `null` or tested with `instanceof`.
fn is_pure_data(ctx: &Ctx, expression: u32) -> bool {
    let is_value = |kind: Type| matches!(kind.unboxed_or_same(), Type::Primitive(name) if name != "void");
    let operator = ctx
        .parent(expression)
        .filter(|parent| ctx.is(*parent, "InfixExpression"));
    let operator = operator.map(|parent| ctx.text(parent, "Operator"));
    let is_null_checked = || other_operand(ctx, expression).is_some_and(|other| ctx.is(other, "NullLiteral"));
    TEXTS.iter().any(|name| ctx.type_is(expression, name))
        || ctx.type_of(expression).is_some_and(is_value)
        || match operator.as_deref() {
            Some("instanceof") => true,
            Some("==" | "!=") => is_null_checked(),
            _ => false,
        }
}

impl<'c, 'm, 'a, 't> Degrees<'c, 'm, 'a, 't> {
    pub fn new(ctx: &'c Ctx<'m, 'a, 't>) -> Self {
        let (known, shapes) = (HashMap::new(), Shapes::new(ctx));
        Degrees { ctx, known, shapes }
    }

    pub fn of(&mut self, expression: Option<u32>) -> i64 {
        let Some(expression) = expression else { return TRUSTED };
        if let Some(known) = self.known.get(&expression) {
            return *known;
        }
        self.known.insert(expression, OPEN);
        let found = self.work_out(expression);
        self.known.insert(expression, found);
        found
    }

    fn work_out(&mut self, expression: u32) -> i64 {
        let ctx = self.ctx;
        match ctx.name(expression) {
            "MethodCall" => self.of_call(expression),
            "FieldAccess" => self.of_field(expression),
            "VariableAccess" => self.of_variable(expression),
            "ArrayAccess" => self.of(ctx.qualifier(expression)),
            "TypeExpression" | "ThisExpression" | "SuperExpression" => TRUSTED,
            _ => ACCESSIBLE,
        }
    }

    fn of_call(&mut self, call: u32) -> i64 {
        let ctx = self.ctx;
        let source = ctx.tree.nodes[call as usize].source;
        let resolved = source.and_then(|source| ctx.machine.resolver.resolve_call_surely(source));
        let (Some(resolved), Some(qualifier)) = (resolved, ctx.qualifier(call)) else {
            return ACCESSIBLE;
        };
        let is_made_here = resolved.method.is_static
            || is_unqualified_instance(ctx, qualifier)
            || is_factory(ctx, qualifier)
            || has_class_ending(ctx, qualifier, "Builder");
        if is_made_here || is_pure_data(ctx, call) {
            return ACCESSIBLE;
        }
        let away = i64::from(!self.keeps_distance(call, qualifier, &resolved));
        away + self.of(Some(qualifier))
    }

    /// Whether what a call gives belongs to its receiver: an element of a container, or a changed form of it.
    fn keeps_distance(&mut self, call: u32, qualifier: u32, resolved: &Call) -> bool {
        let ctx = self.ctx;
        self.is_container(&Type::class(&resolved.declaring))
            || !getter_call(ctx, call)
            || ctx
                .type_of(call)
                .is_some_and(|kind| !ctx.machine.bound_typed(call) && self.is_container(&kind))
            || self.shapes.are_related(qualifier, call)
    }

    fn is_container(&self, kind: &Type) -> bool {
        let index = self.ctx.machine.resolver.index;
        match kind {
            Type::Array(_) => true,
            Type::Class(name, _) => {
                index.get(name).is_some_and(|info| info.package == "java.util")
                    || CONTAINERS.iter().any(|container| index.is_subtype(name, container))
            }
            _ => false,
        }
    }

    fn of_field(&mut self, access: u32) -> i64 {
        let ctx = self.ctx;
        if self.is_own_field(access) || is_pure_data(ctx, access) {
            return ACCESSIBLE;
        }
        let Some(qualifier) = ctx.qualifier(access).filter(|_| ctx.is(access, "FieldAccess")) else {
            return ACCESSIBLE;
        };
        let is_length = ctx.text(access, "Name") == "length" && matches!(ctx.type_of(qualifier), Some(Type::Array(_)));
        i64::from(!is_length) + self.of(Some(qualifier))
    }

    /// PMD's `isRefToFieldOfThisClass`.
    fn is_own_field(&self, access: u32) -> bool {
        let ctx = self.ctx;
        if ctx.is(access, "VariableAccess") {
            return ctx.field_modifiers(access).is_some_and(|(is_static, _)| !is_static);
        }
        let index = ctx.machine.resolver.index;
        let Some(owner) = ctx.qualifier(access).and_then(|qualifier| ctx.type_of(qualifier)) else {
            return false;
        };
        let owner = owner.erased().name();
        let around = ctx.enclosing_type(access).and_then(|class| ctx.class_name(class));
        match index.field(&owner, &ctx.text(access, "Name")) {
            Some((declaring, _)) => Some(&declaring.name) == around.as_ref(),
            None => index.get(&owner).is_some_and(|info| info.record_components.is_some()) && Some(owner) == around,
        }
    }

    /// The farthest of the values that reach a variable.
    fn of_variable(&mut self, access: u32) -> i64 {
        let ctx = self.ctx;
        let Some(reaching) = ctx.flow().reaching_assignments(ctx, access) else {
            let is_field = ctx.field_modifiers(access).is_some();
            return if is_field { self.of_field(access) } else { TRUSTED };
        };
        let degrees = reaching.into_iter().map(|assigned| self.of_assigned(assigned));
        degrees.max().unwrap_or(TRUSTED)
    }

    fn of_assigned(&mut self, (variable, value): (Option<u32>, u32)) -> i64 {
        let ctx = self.ctx;
        if let Some(variable) = variable {
            if crate::java::pmd::coded::flow::is_foreach_variable(ctx, variable) {
                let each = ctx.enclosing(variable, &["ForeachStatement"]);
                return self.of(each.and_then(|each| ctx.nth(each, 1)));
            }
            let holder = ctx.parent(variable).map(|parent| ctx.name(parent));
            if matches!(holder, Some("FormalParameter" | "LambdaParameter")) {
                return ACCESSIBLE;
            }
        }
        self.of(Some(value).filter(|value| ctx.is_expression(*value)))
    }
}
