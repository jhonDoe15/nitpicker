//! NM_WRONG_PACKAGE and NM_VERY_CONFUSING, each with its _INTENTIONAL twin, measured on test code: an instance method
//! that is neither private nor abstract looks like it overrides one of a superclass, but a parameter has a class of the
//! same simple name from another package (the first), or the name is written with other capitals (the second).
//! - Only superclasses the run itself compiles count, not interfaces and not library classes. The other method must
//!   not be private, static or abstract, and must return the same erased type.
//! - Nothing is reported when a class above the highest one with such a method declares the method exactly.
//! - Of several such methods it names the one of the class that comes first in the alphabet.
//! - Priority 1; one less when a superclass has the exact method too, whatever its visibility, and one less when the
//!   method, or the one it misses, is `@Deprecated`.
//! - When the class declares both, it is the _INTENTIONAL pattern, one priority less, and nothing when a superclass
//!   also has the exact method.
//! - One finding on the first line of the method's code, for NM_WRONG_PACKAGE one for each parameter that differs.
//!
//! SpotBugs skips a method named `a` as obfuscated; that is not copied.
use super::super::classes::lines;
use super::super::statements::member_label;
use super::super::{Context, names, place};
use crate::java::helpers::has_modifier;
use crate::java::types::model::{ClassInfo, Method, Type};
use tree_sitter::Node;

pub const WRONG: &str = "NM_WRONG_PACKAGE";
pub const WRONG_ON_PURPOSE: &str = "NM_WRONG_PACKAGE_INTENTIONAL";
pub const CAPITALS: &str = "NM_VERY_CONFUSING";
pub const CAPITALS_ON_PURPOSE: &str = "NM_VERY_CONFUSING_INTENTIONAL";

/// The binary name of a parameter's type, without the brackets of an array, and those brackets.
fn written(context: &Context, kind: &Type) -> (String, String) {
    let mut brackets = String::new();
    let mut inner = kind;
    while let Type::Array(element) = inner {
        brackets.push_str("[]");
        inner = element;
    }
    let name = match inner {
        Type::Class(class, _) => names::binary(context, class),
        other => other.name(),
    };
    (name, brackets)
}

fn alike(context: &Context, one: &Type, other: &Type) -> bool {
    let ((one, brackets), (other, others)) = (written(context, one), written(context, other));
    brackets == others && names::short(&one) == names::short(&other)
}

fn deprecated(method: &Method) -> bool {
    method
        .detail
        .annotations
        .iter()
        .any(|name| name == "java.lang.Deprecated")
}

/// A method of a superclass, with how many classes up it is and the class.
#[derive(Clone, Copy)]
struct Above<'i> {
    up: usize,
    class: &'i str,
    method: &'i Method,
}

impl Above<'_> {
    fn open(&self) -> bool {
        !self.method.is_private && !self.method.is_static
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Slip {
    Package,
    Capitals,
}

/// The method a declaration may miss, as its class has it.
struct Own<'c, 'i> {
    context: &'c Context<'i>,
    info: &'i ClassInfo,
    method: &'i Method,
}

impl<'i> Own<'_, 'i> {
    fn slips(&self, other: &Method, slip: Slip) -> bool {
        if slip == Slip::Capitals {
            return other.name != self.method.name
                && other.name.eq_ignore_ascii_case(&self.method.name)
                && other.parameters == self.method.parameters;
        }
        let mut pairs = other.parameters.iter().zip(&self.method.parameters);
        other.name == self.method.name
            && other.parameters.len() == self.method.parameters.len()
            && other.parameters != self.method.parameters
            && pairs.all(|(one, other)| alike(self.context, one, other))
    }

    fn same(&self, other: &Method) -> bool {
        other.name == self.method.name && other.parameters == self.method.parameters
    }

    /// The methods of the superclasses with the same return type that a test picks.
    fn above(&self, picks: impl Fn(&Method) -> bool) -> Vec<Above<'i>> {
        let index = self.context.resolver.index;
        let mut found = Vec::new();
        for (up, class) in index.superclasses(&self.info.name).iter().enumerate().skip(1) {
            let Some(info) = index
                .get(class)
                .filter(|_| self.context.project.sources.contains_key(class))
            else {
                continue;
            };
            let methods = info.methods.iter();
            found.extend(
                methods
                    .filter(|method| method.returns == self.method.returns && picks(method))
                    .map(|method| Above {
                        up,
                        class: &info.name,
                        method,
                    }),
            );
        }
        found
    }

    /// The method missed, whether the class declares it too, and the priority.
    fn missed(&self, slip: Slip) -> Option<(Above<'i>, bool, u8)> {
        let found: Vec<Above> = self
            .above(|method| self.slips(method, slip))
            .into_iter()
            .filter(|above| above.open() && !above.method.is_abstract)
            .collect();
        let shown = |above: &Above| -> (String, String, Vec<String>) {
            let parameters = above.method.parameters.iter();
            (
                names::binary(self.context, above.class),
                above.method.name.clone(),
                parameters.map(|kind| written(self.context, kind).0).collect(),
            )
        };
        let missed = *found.iter().min_by_key(|above| shown(above))?;
        let exact = self.above(|method| self.same(method));
        let highest = exact.iter().filter(|above| above.open()).map(|above| above.up).max();
        if highest > found.iter().map(|above| above.up).max() {
            return None;
        }
        let both = self
            .info
            .methods
            .iter()
            .any(|method| method.name == missed.method.name && method.parameters == missed.method.parameters);
        let priority = 1
            + u8::from(!exact.is_empty())
            + u8::from(both)
            + u8::from(deprecated(self.method) || deprecated(missed.method));
        (priority < 3 && !(both && !exact.is_empty())).then_some((missed, both, priority))
    }

    /// The types that differ, as the message names them.
    fn differing(&self, missed: &Method) -> Vec<(String, String)> {
        let pairs = self.method.parameters.iter().zip(&missed.parameters);
        let name = |kind: &Type| {
            let (name, brackets) = written(self.context, kind);
            format!("{name}{brackets}")
        };
        pairs
            .filter(|(one, other)| one != other)
            .map(|(one, other)| (name(one), name(other)))
            .collect()
    }
}

/// A method as SpotBugs names it: its class and the simple names of its parameters.
fn label_of(context: &Context, class: &str, method: &Method) -> String {
    let listed: Vec<String> = method
        .parameters
        .iter()
        .map(|kind| names::simple(context, kind))
        .collect();
    format!(
        "{}.{}({})",
        names::binary(context, class),
        method.name,
        listed.join(", ")
    )
}

fn report(own: &Own, member: Node, label: &str, slip: Slip) {
    let context = own.context;
    let Some((missed, both, priority)) = own.missed(slip) else {
        return;
    };
    let line = lines::method_start(context, member).unwrap_or(0);
    let other = label_of(context, missed.class, missed.method);
    let place = place::function(&if both {
        label_of(context, &own.info.name, missed.method)
    } else {
        other.clone()
    });
    let add = |rule: &'static str, message: String, mut arguments: Vec<String>| {
        arguments.insert(0, label.to_string());
        context.report_listed(rule, member, line, message, place.clone(), priority, arguments);
    };
    if slip == Slip::Package {
        for (one, other) in own.differing(missed.method) {
            let message = format!(
                "{label} doesn't override method in superclass because parameter type {one} doesn't match superclass parameter type {other}"
            );
            add(if both { WRONG_ON_PURPOSE } else { WRONG }, message, vec![one, other]);
        }
        return;
    }
    let (rule, purpose) = if both {
        (CAPITALS_ON_PURPOSE, " (but perhaps intentional)")
    } else {
        (CAPITALS, "")
    };
    add(
        rule,
        format!("VERY confusing{purpose} to have methods {label} and {other}"),
        vec![other],
    );
}

pub fn check(context: &Context, own: &str, class: Node, members: &[Node]) {
    let index = context.resolver.index;
    let Some(info) = index.get(own) else { return };
    let above = info.superclass.as_ref();
    if !above.is_some_and(|class| context.project.sources.contains_key(class)) {
        return;
    }
    for member in members
        .iter()
        .copied()
        .filter(|member| member.kind() == "method_declaration")
    {
        let skipped = ["private", "static", "abstract"];
        if skipped.iter().any(|modifier| has_modifier(member, modifier)) {
            continue;
        }
        let Some(name) = member.child_by_field_name("name").map(|name| context.text(name)) else {
            continue;
        };
        let parameters = context.resolver.parameters(member.child_by_field_name("parameters")).0;
        let method = info
            .methods
            .iter()
            .find(|method| method.name == name && method.parameters == parameters);
        let (Some(method), Some(label)) = (method, member_label(context, own, class, member)) else {
            continue;
        };
        let declared = Own { context, info, method };
        report(&declared, member, &label, Slip::Package);
        report(&declared, member, &label, Slip::Capitals);
    }
}
