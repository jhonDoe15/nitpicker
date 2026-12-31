//! Methods meant as `equals(Object)` or `compareTo(Object)` that take another type, so that nothing calls them where
//! the JDK compares objects: `equals` of the class's own type (EQ_SELF_USE_OBJECT, EQ_SELF_NO_OBJECT, and
//! EQ_DONT_DEFINE_EQUALS_FOR_ENUM in an enum), `equals` of its direct superclass (EQ_OTHER_USE_OBJECT,
//! EQ_OTHER_NO_OBJECT), and `compareTo` of its own type beside an inherited one (CO_SELF_NO_OBJECT). The `_USE_OBJECT`
//! patterns are for a class whose `equals(Object)` is that of `Object`, the `_NO_OBJECT` ones for an inherited one.
use super::super::classes::{Shape, lines};
use super::super::{Context, lombok, names, place};
use super::equals::{Above, above_seen, is, methods, takes};
use super::hashcode;
use crate::java::helpers::has_modifier;
use crate::java::types::model::{OBJECT, Type};
use tree_sitter::Node;

pub const PATTERNS: &[&str] = &[
    "EQ_SELF_USE_OBJECT",
    "EQ_SELF_NO_OBJECT",
    "EQ_OTHER_USE_OBJECT",
    "EQ_OTHER_NO_OBJECT",
    "EQ_DONT_DEFINE_EQUALS_FOR_ENUM",
    "CO_SELF_NO_OBJECT",
];

/// The methods of that name with one parameter, a body and the given primitive result.
fn one_parameter<'t>(context: &Context, shape: &Shape<'t>, name: &str, result: &str) -> Vec<(Node<'t>, Type)> {
    let written = |method: Node| {
        method
            .child_by_field_name("type")
            .is_some_and(|written| context.text(written) == result)
    };
    methods(context, shape, name)
        .into_iter()
        .filter(|(method, _)| written(*method) && !has_modifier(*method, "abstract"))
        .filter_map(|(method, parameters)| <[Type; 1]>::try_from(parameters).ok().map(|[only]| (method, only)))
        .collect()
}

struct Report<'c, 'a, 't> {
    context: &'c Context<'a>,
    shape: &'c Shape<'t>,
    binary: String,
}

impl Report<'_, '_, '_> {
    fn add(&self, pattern: &'static str, method: Node, priority: u8, message: String, argument: String, shown: String) {
        let label = names::method(self.context, &self.shape.own, method, None);
        let line = lines::method_start(self.context, method).unwrap_or(0);
        self.context.report_listed(
            pattern,
            method,
            line,
            format!("{} {message}", self.binary),
            format!("{}@{shown}", place::function(&label)),
            priority,
            vec![self.binary.clone(), argument],
        );
    }

    fn own(&self, pattern: &'static str, method: Node, priority: u8, message: &str) {
        let short = names::short(&self.binary).to_string();
        let named = self
            .context
            .text(method.child_by_field_name("name").unwrap_or(method))
            .to_string();
        let message = format!("defines {named}({short}) method {message}");
        self.add(
            pattern,
            method,
            priority,
            message,
            short.clone(),
            format!("{named}({short})"),
        );
    }
}

/// The direct superclass: `Enum` for an enum, the enum for the class of a constant's body.
fn direct_superclass(context: &Context, shape: &Shape) -> Option<String> {
    if shape.class.kind() == "enum_declaration" {
        return Some("java.lang.Enum".to_string());
    }
    context.resolver.index.get(&shape.own)?.superclass.clone()
}

fn declares_object(context: &Context, shape: &Shape) -> bool {
    lombok::written(context, &shape.own).any(|method| method.name == "equals")
        || methods(context, shape, "equals")
            .iter()
            .any(|(_, parameters)| takes(parameters, OBJECT))
}

fn equals(context: &Context, shape: &Shape, report: &Report) {
    let candidates = one_parameter(context, shape, "equals", "boolean");
    let candidates: Vec<(Node, Type)> = candidates
        .into_iter()
        .filter(|(method, _)| has_modifier(*method, "public"))
        .collect();
    if candidates.is_empty() || declares_object(context, shape) {
        return;
    }
    let inherits = match above_seen(context.resolver.index, &shape.own) {
        Above::Object => shape.class.kind() == "enum_declaration" || in_enum(shape),
        Above::Declared(..) => true,
        Above::Unknown | Above::Own => return,
    };
    if let Some((method, _)) = candidates.iter().find(|(_, kind)| is(kind, &shape.own)) {
        if shape.class.kind() == "enum_declaration" {
            let short = names::short(&report.binary).to_string();
            let line = lines::method_start(context, *method).unwrap_or(0);
            let label = names::method(context, &shape.own, *method, None);
            context.report_listed(
                "EQ_DONT_DEFINE_EQUALS_FOR_ENUM",
                *method,
                line,
                format!("Enum {} defines equals({short})", report.binary),
                format!("{}@equals({short})", place::function(&label)),
                1,
                vec![report.binary.clone(), short],
            );
        } else if inherits {
            if !has_modifier(shape.class, "abstract") {
                report.own("EQ_SELF_NO_OBJECT", *method, 2, "but not equals(Object)");
            }
        } else if let Some(priority) = hashcode::self_equals_priority(context, shape) {
            report.own(
                "EQ_SELF_USE_OBJECT",
                *method,
                priority,
                "and uses Object.equals(Object)",
            );
        }
        return;
    }
    let Some(above) = direct_superclass(context, shape).filter(|above| above != OBJECT) else {
        return;
    };
    let index = context.resolver.index;
    let same = |parameters: &[Type]| takes(parameters, &above);
    let overrides = std::iter::once(above.clone())
        .chain(index.superclasses(&above))
        .filter_map(|name| index.get(&name))
        .any(|info| {
            info.methods
                .iter()
                .any(|method| method.name == "equals" && same(&method.parameters))
        });
    let Some((method, kind)) = candidates
        .iter()
        .find(|(_, kind)| is(kind, &above))
        .filter(|_| !overrides)
    else {
        return;
    };
    let shown = format!("equals({})", names::simple(context, kind));
    let (pattern, end) = if inherits {
        ("EQ_OTHER_NO_OBJECT", "method that doesn't override equals(Object)")
    } else {
        ("EQ_OTHER_USE_OBJECT", "method and uses Object.equals(Object)")
    };
    let near = names::package_of(&names::binary(context, &above)) == names::package_of(&report.binary);
    let holder = if near {
        names::short(&report.binary)
    } else {
        report.binary.as_str()
    };
    let place = format!("{holder}.{shown}");
    report.add(pattern, *method, 2, format!("defines {shown} {end}"), shown, place);
}

/// The class of an enum constant's body.
fn in_enum(shape: &Shape) -> bool {
    shape.class.kind() == "enum_constant"
}

fn compare_to(context: &Context, shape: &Shape, report: &Report) {
    let candidates = one_parameter(context, shape, "compareTo", "int");
    let Some((method, _)) = candidates.iter().find(|(_, kind)| is(kind, &shape.own)) else {
        return;
    };
    let index = context.resolver.index;
    if direct_superclass(context, shape).is_none_or(|above| above == OBJECT || index.get(&above).is_none()) {
        return;
    }
    let compared = index.arguments_as(&index.declared(&shape.own), "java.lang.Comparable");
    let bridged = |kind: &Type| {
        let argument = compared.as_ref().and_then(|arguments| arguments.first());
        is(kind, OBJECT) || argument.is_some_and(|argument| argument.erased().name() == kind.erased().name())
    };
    if !candidates.iter().any(|(_, kind)| bridged(kind)) {
        report.own("CO_SELF_NO_OBJECT", *method, 2, "but not compareTo(Object)");
    }
}

pub fn check(context: &Context, shape: &Shape) {
    let with_body = matches!(
        shape.class.kind(),
        "class_declaration" | "enum_declaration" | "object_creation_expression" | "enum_constant"
    );
    if !with_body || !context.wants(PATTERNS) {
        return;
    }
    let report = Report {
        context,
        shape,
        binary: names::binary(context, &shape.own),
    };
    equals(context, shape, &report);
    compare_to(context, shape, &report);
}
