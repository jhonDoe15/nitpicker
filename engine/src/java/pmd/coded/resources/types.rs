//! What CloseResource asks of types and variables: whether a node has a resource type, PMD's runtime type of a
//! variable, and the type name its message prints.
use crate::java::helpers::simple_name;
use crate::java::pmd::coded::ctx::Ctx;
use crate::java::pmd::coded::message::written_type;
use crate::java::types::model::Type;

pub struct Settings {
    pub types: Vec<String>,
    pub simple_types: Vec<String>,
    pub close_targets: Vec<String>,
    pub allowed: Vec<String>,
    pub close_not_in_finally: bool,
}

impl Settings {
    pub fn of(ctx: &Ctx) -> Settings {
        let mut close_targets = ctx.property_list("closeTargets", &[]);
        if ctx.property_flag("closeAsDefaultTarget", true) {
            close_targets.push("close".to_string());
        }
        let types = ctx.property_list(
            "types",
            &[
                "java.lang.AutoCloseable",
                "java.sql.Connection",
                "java.sql.Statement",
                "java.sql.ResultSet",
            ],
        );
        let simple_types = types.iter().map(|name| simple_name(name).to_string()).collect();
        let allowed = ctx.property_list(
            "allowedResourceTypes",
            &[
                "java.io.ByteArrayOutputStream",
                "java.io.ByteArrayInputStream",
                "java.io.StringWriter",
                "java.io.CharArrayWriter",
                "java.util.stream.Stream",
                "java.util.stream.IntStream",
                "java.util.stream.LongStream",
                "java.util.stream.DoubleStream",
            ],
        );
        Settings {
            types,
            simple_types,
            close_targets,
            allowed,
            close_not_in_finally: ctx.property_flag("closeNotInFinally", false),
        }
    }
}

/// The symbol of a node's type as PMD sees it: none, resolved, or unresolved with its simple name.
pub enum Symbol {
    Resolved(Type),
    Unresolved(String),
}

pub fn symbol(ctx: &Ctx, id: u32) -> Option<Symbol> {
    if let Some(projected) = projected_var_type(ctx, id) {
        return Some(Symbol::Resolved(projected));
    }
    let kind = ctx.type_of(id)?;
    if (matches!(ctx.name(id), "MethodCall" | "ArrayAccess") && captured(ctx, id)) || super_bound(ctx, id).is_some() {
        return None;
    }
    match &kind {
        Type::Null | Type::Wildcard | Type::Bounded(..) => None,
        Type::Class(name, _) if ctx.machine.resolver.index.get(&kind.erased().name()).is_none() => Some(
            Symbol::Unresolved(name.rsplit(['.', '$']).next().unwrap_or(name).to_string()),
        ),
        _ => Some(Symbol::Resolved(kind)),
    }
}

/// A call (or array element of one) whose result PMD types with a captured wildcard, which has no symbol:
/// `list.get(0)` on a `List<? extends Closeable>`, or `s.arr()[0]` on `Arr<? super FileInputStream>`.
fn captured(ctx: &Ctx, call: u32) -> bool {
    capture(ctx, call).is_some()
}

/// The wildcard a call's result is captured from, with the declared bound of the type parameter it fills.
fn capture(ctx: &Ctx, call: u32) -> Option<(Type, Type)> {
    ctx.machine.captured_result(call)
}

/// For a `var` initialized with a `? super` capture (`var c = s.get()`), Java upward projection types uses of `c`
/// with the capture's upper bound (`Closeable`), not the wildcard's lower bound (`FileInputStream`).
fn projected_var_type(ctx: &Ctx, id: u32) -> Option<Type> {
    projected_var_type_depth(ctx, id, 0)
}

fn projected_var_type_depth(ctx: &Ctx, id: u32, depth: usize) -> Option<Type> {
    if depth > 8 {
        return None;
    }
    if ctx.is(id, "VariableId") && type_node(ctx, id).is_none() {
        return initializer(ctx, id).and_then(|init| projected_var_type_depth(ctx, init, depth + 1));
    }
    if !ctx.is(id, "VariableAccess") {
        return None;
    }
    let declared = ctx.usages().declaration(id)?;
    if type_node(ctx, declared).is_some() {
        return None;
    }
    super_bound(ctx, declared)
        .or_else(|| initializer(ctx, declared).and_then(|init| projected_var_type_depth(ctx, init, depth + 1)))
}

/// For a `? super` capture, which PMD types as a variable with the parameter's declared bound as its upper bound: that
/// bound. The call/array-access/conditional itself, or a `var` declared with it.
fn super_bound(ctx: &Ctx, id: u32) -> Option<Type> {
    let expr = if ctx.is(id, "VariableId") && type_node(ctx, id).is_none() {
        initializer(ctx, id)?
    } else {
        id
    };
    if ctx.is(expr, "ConditionalExpression") {
        let (then, otherwise) = (ctx.nth(expr, 1)?, ctx.nth(expr, 2)?);
        if ctx.is(otherwise, "NullLiteral") {
            return super_bound(ctx, then);
        }
        if ctx.is(then, "NullLiteral") {
            return super_bound(ctx, otherwise);
        }
        if let (Some(a), Some(b)) = (super_bound(ctx, then), super_bound(ctx, otherwise)) {
            return Some(ctx.machine.resolver.shared(&a, &b));
        }
        return None;
    }
    if !matches!(ctx.name(expr), "MethodCall" | "ArrayAccess") {
        return None;
    }
    match capture(ctx, expr)? {
        (Type::Bounded(true, _), bound) => Some(bound),
        _ => None,
    }
}

fn resolved(ctx: &Ctx, id: u32) -> bool {
    matches!(symbol(ctx, id), Some(Symbol::Resolved(_)))
}

/// PMD `isNodeInstanceOfResourceType`.
pub fn instance_of_resource(ctx: &Ctx, settings: &Settings, id: Option<u32>) -> bool {
    let Some(id) = id else { return false };
    if let Some(bound) = super_bound(ctx, id).or_else(|| projected_var_type(ctx, id)) {
        let index = &ctx.machine.resolver.index;
        return settings.types.iter().any(|kind| index.is_subtype(&bound.name(), kind));
    }
    settings.types.iter().any(|kind| ctx.type_is(id, kind))
}

/// PMD `isResourceTypeOrSubtype`.
pub fn resource_or_subtype(ctx: &Ctx, settings: &Settings, id: u32) -> bool {
    match symbol(ctx, id) {
        Some(Symbol::Resolved(_)) => instance_of_resource(ctx, settings, Some(id)),
        Some(Symbol::Unresolved(name)) => settings.types.contains(&name) || settings.simple_types.contains(&name),
        None => false,
    }
}

/// PMD `isAllowedResourceType`: an exact match only.
pub fn allowed(ctx: &Ctx, settings: &Settings, id: Option<u32>) -> bool {
    id.is_some_and(|id| settings.allowed.iter().any(|kind| ctx.type_is_exactly(id, kind)))
}

/// The value a `VariableId` is declared with.
pub fn initializer(ctx: &Ctx, variable: u32) -> Option<u32> {
    let declarator = ctx
        .parent(variable)
        .filter(|parent| ctx.is(*parent, "VariableDeclarator"))?;
    ctx.nth(declarator, 1)
}

/// The declaration that holds the modifiers and the written type of a `VariableId`.
pub fn declaration(ctx: &Ctx, variable: u32) -> Option<u32> {
    let parent = ctx.parent(variable)?;
    if ctx.is(parent, "VariableDeclarator") {
        ctx.parent(parent)
    } else {
        Some(parent)
    }
}

/// PMD `VariableId.getTypeNode()`.
pub fn type_node(ctx: &Ctx, variable: u32) -> Option<u32> {
    let holder = declaration(ctx, variable)?;
    ctx.kids(holder).iter().copied().find(|kid| ctx.type_node(*kid))
}

/// PMD `getTypeOfVariable`: the value when the type is inferred or the value has a known class, else the written type.
pub fn type_of_variable(ctx: &Ctx, variable: u32) -> Option<u32> {
    let value = initializer(ctx, variable);
    let runtime = value.filter(|value| {
        type_node(ctx, variable).is_none()
            || (!ctx.is(*value, "MethodCall") && !ctx.is(*value, "NullLiteral") && resolved(ctx, *value))
    });
    runtime.or_else(|| type_node(ctx, variable))
}

/// PMD `getResourceTypeName`; nothing where PMD fails on a missing type.
pub fn type_name(ctx: &Ctx, variable: u32, kind: Option<u32>) -> Option<String> {
    let kind = kind?;
    let mut out = String::new();
    if ctx.type_node(kind) {
        written_type(ctx, kind, &mut out);
        return Some(out);
    }
    match symbol(ctx, kind) {
        Some(Symbol::Resolved(found)) => Some(shown_name(&found)),
        Some(Symbol::Unresolved(name)) => Some(name),
        None => {
            let local = ctx.enclosing(variable, &["LocalVariableDeclaration"]);
            match local.and_then(|local| ctx.kids(local).iter().copied().find(|kid| ctx.type_node(*kid))) {
                Some(written) => {
                    written_type(ctx, written, &mut out);
                    Some(out)
                }
                None => Some(ctx.text(variable, "Name")),
            }
        }
    }
}

fn shown_name(kind: &Type) -> String {
    match kind {
        Type::Array(element) => format!("{}[]", shown_name(element)),
        Type::Class(name, _) => {
            let erased = name.split('&').next().unwrap_or(name);
            erased
                .rsplit(['.', '$'])
                .next()
                .unwrap_or(erased)
                .trim_start_matches(|c: char| c.is_ascii_digit())
                .to_string()
        }
        other => other.name(),
    }
}
