//! Port of PMD's `UnnecessaryBoxing`: conversions between primitive values and their boxes that the place would make.
use super::context::lambdas::returned_from;
use super::context::place::{Kind, Place};
use super::context::relations::{Types, is_boxed, is_numeric, is_primitive, unbox};
use crate::java::pmd::coded::ctx::{Ctx, Hit};
use crate::java::pmd::coded::hit_with;
use crate::java::pmd::coded::naming::capitalized;
use crate::java::types::expr::Call;
use crate::java::types::model::Type;

const UNBOXING: &[&str] = &[
    "booleanValue",
    "charValue",
    "byteValue",
    "shortValue",
    "intValue",
    "longValue",
    "floatValue",
    "doubleValue",
];

/// The parents whose first child can be the receiver of a member.
const QUALIFIED: &[&str] = &[
    "ArrayAccess",
    "ConstructorCall",
    "ExplicitConstructorInvocation",
    "FieldAccess",
    "MethodCall",
    "MethodReference",
];

fn simple(kind: &Type) -> String {
    let name = kind.name();
    name.rsplit('.').next().unwrap_or(&name).to_string()
}

struct Check<'x, 'c, 'm, 'a, 't> {
    types: &'x Types<'c, 'm, 'a, 't>,
    /// The call that converts, and the types it takes and gives.
    call: u32,
    source: &'x Type,
    output: &'x Type,
    place: Place,
}

impl Check<'_, '_, '_, '_, '_> {
    fn is_subtype(&self, from: &Type, to: &Type) -> bool {
        let at = self.types.source(self.call);
        at.is_some_and(|at| self.types.is_subtype(at, from, to))
    }

    /// PMD's `implicitConversionResult`.
    fn converted(&self, from: &Type, target: &Type) -> Option<Type> {
        if self.place.kind == Kind::Cast {
            return Some(match (is_primitive(from), is_primitive(target)) {
                (true, false) => from.clone().boxed(),
                (false, true) => unbox(from),
                _ if is_numeric(from) && is_numeric(target) => target.clone(),
                _ => from.clone(),
            });
        }
        let made = if is_primitive(target) {
            unbox(from)
        } else {
            from.clone().boxed()
        };
        let fits = is_primitive(&unbox(from)) || !is_primitive(target);
        let result = if is_primitive(target) {
            target.clone()
        } else {
            made.clone()
        };
        (fits && self.is_subtype(&made, target)).then_some(result)
    }

    fn is_made_by(&self, target: &Type) -> bool {
        let (source, output) = (self.source, self.output);
        let keeps_value = self.is_subtype(&source.clone().boxed(), &output.clone().boxed())
            || self.is_subtype(&unbox(source), &unbox(output));
        let direct = self.converted(source, target);
        direct.is_some() && direct == self.converted(output, target) && keeps_value
    }

    fn is_result_of_untyped_lambda(&self) -> bool {
        let ctx = self.types.ctx;
        let inferred = |parameter: &u32| !ctx.kids(*parameter).iter().any(|kid| ctx.type_node(*kid));
        returned_from(self.types, self.call)
            .and_then(|lambda| ctx.kid(lambda, "LambdaParameterList"))
            .is_some_and(|list| ctx.kids(list).iter().any(inferred))
    }

    fn is_receiver(&self) -> bool {
        let ctx = self.types.ctx;
        let holder = ctx
            .parent(self.call)
            .filter(|parent| QUALIFIED.contains(&ctx.name(*parent)));
        holder.is_some_and(|holder| ctx.nth(holder, 0) == Some(self.call))
    }

    fn reason(&self) -> Option<String> {
        let (source, output) = (self.source, self.output);
        let target = self.place.target.as_ref();
        let is_boxing = is_primitive(source) && !is_primitive(output);
        if is_boxing && target.is_none() && self.is_receiver() {
            return None;
        }
        if source == output {
            return Some("boxing of boxed value".to_string());
        }
        if !self.is_result_of_untyped_lambda() && !target.is_some_and(|target| self.is_made_by(target)) {
            return None;
        }
        if unbox(source) == *output {
            return Some("explicit unboxing".to_string());
        }
        if source.clone().boxed() == *output {
            return Some("explicit boxing".to_string());
        }
        let target = target?;
        let through = if output == target {
            String::new()
        } else {
            format!(" through {}", simple(output))
        };
        Some(format!(
            "explicit conversion from {} to {}{through}",
            simple(source),
            simple(target)
        ))
    }
}

/// `Integer.valueOf("2")` where an `int` is wanted.
fn parses(place: &Place, output: &Type) -> Option<String> {
    let target = place.target.as_ref().filter(|target| unbox(output) == **target)?;
    let (class, name) = (simple(output), capitalized(&target.name()));
    Some(format!("implicit unboxing. Use {class}.parse{name}(...) instead"))
}

fn boxes_text(resolved: &Call) -> bool {
    let taken = &resolved.method.parameters;
    matches!(taken.len(), 1 | 2) && taken[0] == Type::class("java.lang.String")
}

/// What a call converts, when it turns a value into its box or back.
fn converted(ctx: &Ctx, call: u32, resolved: &Call) -> Option<u32> {
    let method = &resolved.method;
    if ctx.method_name(call) == "valueOf" {
        let takes_value = method.is_static && matches!(method.parameters.as_slice(), [Type::Primitive(_)]);
        return takes_value.then(|| ctx.arguments(call).first().copied()).flatten();
    }
    let gives_value = !method.is_static && method.parameters.is_empty() && is_primitive(&method.returns);
    gives_value.then(|| ctx.qualifier(call)).flatten()
}

fn check_call(types: &Types, call: u32) -> Option<String> {
    let ctx = types.ctx;
    let resolved = ctx.machine.resolver.resolve_call_surely(types.source(call)?)?;
    let output = Type::class(&resolved.declaring);
    if !is_boxed(&output) {
        return None;
    }
    if let Some(operand) = converted(ctx, call, &resolved) {
        return check(types, call, operand);
    }
    let is_parse = ctx.method_name(call) == "valueOf" && resolved.method.is_static && boxes_text(&resolved);
    is_parse.then(|| parses(&Place::of(types, call), &output)).flatten()
}

fn check(types: &Types, call: u32, operand: u32) -> Option<String> {
    let place = Place::of(types, call);
    let (source, output) = (&types.of(operand)?, &types.of(call)?);
    let check = Check {
        types,
        call,
        source,
        output,
        place,
    };
    check.reason()
}

fn check_constructor(types: &Types, call: u32) -> Option<String> {
    let [operand] = types.ctx.arguments(call).as_slice().try_into().ok()?;
    let makes_box = types.of(call).is_some_and(|kind| is_boxed(&kind));
    let takes_value = || types.of(operand).is_some_and(|kind| is_primitive(&kind));
    (makes_box && takes_value())
        .then(|| check(types, call, operand))
        .flatten()
}

pub fn unnecessary_boxing(ctx: &Ctx, out: &mut Vec<Hit>) {
    let types = std::cell::OnceCell::new();
    let types = || types.get_or_init(|| Types::new(ctx));
    for call in ctx.all_of(&["ConstructorCall", "MethodCall"]) {
        let reason = if ctx.is(call, "ConstructorCall") {
            check_constructor(types(), call)
        } else {
            let name = ctx.method_name(call);
            let converts = name == "valueOf" || UNBOXING.contains(&name.as_str());
            converts.then(|| check_call(types(), call)).flatten()
        };
        out.extend(reason.map(|reason| hit_with(call, &[&reason])));
    }
}
