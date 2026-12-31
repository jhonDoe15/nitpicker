//! Ports of PMD's rules that count: complexity, size, parameters, imports, public members, nested `if`s and the
//! statements of a switch, each with the limit a ruleset sets.
mod cognitive;
mod counts;
mod cyclomatic;
mod ncss;
mod npath;

use super::Port;
use super::ctx::{Ctx, Hit, TYPE_DECLARATIONS};
use super::hit_with;
use super::message::signature;

type Limit = (&'static str, i64);

/// A counting rule: its port, the limits it reads with their defaults, and the list property of its options.
struct Counting {
    port: Port,
    limits: &'static [Limit],
    options: Option<(&'static str, &'static [&'static str])>,
}

fn counting(class: &str) -> Option<Counting> {
    let (port, limits): (Port, &'static [Limit]) = match class {
        "CyclomaticComplexityRule" => (cyclomatic::cyclomatic_complexity, cyclomatic::LIMITS),
        "NcssCountRule" => (ncss::ncss_count, ncss::LIMITS),
        "CognitiveComplexityRule" => (cognitive::cognitive_complexity, cognitive::LIMITS),
        "NPathComplexityRule" => (npath::npath_complexity, npath::LIMITS),
        "ExcessiveParameterListRule" => (counts::excessive_parameter_list, counts::TEN),
        "ExcessiveImportsRule" => (counts::excessive_imports, counts::THIRTY),
        "ExcessivePublicCountRule" => (counts::excessive_public_count, counts::FORTY_FIVE),
        "SwitchDensityRule" => (counts::switch_density, counts::TEN),
        "AvoidDeeplyNestedIfStmtsRule" => (counts::avoid_deeply_nested_ifs, counts::DEPTH),
        _ => return None,
    };
    let options = match class {
        "CyclomaticComplexityRule" => Some(cyclomatic::OPTIONS),
        "NcssCountRule" => Some(ncss::OPTIONS),
        _ => None,
    };
    Some(Counting { port, limits, options })
}

pub fn port(class: &str) -> Option<Port> {
    counting(class).map(|rule| rule.port)
}

/// Why a counting rule cannot run on the engine with these properties: one it does not have, or a value PMD refuses.
pub fn property_problem(class: &str, properties: &mut dyn Iterator<Item = (&str, &str)>) -> Option<String> {
    let rule = counting(class)?;
    let mut refused = properties.filter(|(name, value)| {
        let is_read = if rule.limits.iter().any(|(limit, _)| limit == name) {
            value.trim().parse::<i32>().is_ok_and(|level| level > 0)
        } else {
            rule.options.is_some_and(|(property, known)| {
                property == *name && !value.trim().is_empty() && options_in(value).all(|option| known.contains(&option))
            })
        };
        !is_read
    });
    let (name, value) = refused.next()?;
    Some(format!("property {name} has a value the engine does not read: {value}"))
}

fn options_in(value: &str) -> impl Iterator<Item = &str> {
    value.split(',').map(str::trim).filter(|option| !option.is_empty())
}

fn limit(ctx: &Ctx, (name, default): Limit) -> i64 {
    ctx.property(name)
        .and_then(|value| value.trim().parse().ok())
        .unwrap_or(default)
}

fn has_option(ctx: &Ctx, (property, _): (&str, &[&str]), wanted: &str) -> bool {
    ctx.property(property)
        .is_some_and(|value| options_in(value).any(|option| option == wanted))
}

/// For every node, its own count and those of the nodes below it. A closed node gives its parent only its own count.
fn sums(ctx: &Ctx, own: impl Fn(u32) -> i64, closed: impl Fn(u32) -> bool) -> Vec<i64> {
    let mut found = vec![0; ctx.tree.nodes.len()];
    for node in (0..found.len() as u32).rev() {
        let count = own(node);
        found[node as usize] += count;
        let Some(parent) = ctx.parent(node) else {
            continue;
        };
        found[parent as usize] += if closed(node) { count } else { found[node as usize] };
    }
    found
}

/// The methods and constructors of a file, in document order.
fn executables(ctx: &Ctx) -> Vec<u32> {
    ctx.all_of(&["MethodDeclaration", "ConstructorDeclaration"])
}

fn types(ctx: &Ctx) -> Vec<u32> {
    ctx.all_of(TYPE_DECLARATIONS)
}

/// The methods and constructors that a type declares itself.
fn operations(ctx: &Ctx, declaration: u32) -> Vec<u32> {
    let mut found = ctx.declarations(declaration, "MethodDeclaration");
    found.extend(ctx.declarations(declaration, "ConstructorDeclaration"));
    found
}

fn kind_of(ctx: &Ctx, executable: u32) -> &'static str {
    if ctx.is(executable, "MethodDeclaration") {
        "method"
    } else {
        "constructor"
    }
}

/// A finding on a method or constructor: its kind, its signature and what else the message holds.
fn executable_hit(ctx: &Ctx, executable: u32, rest: &[&str]) -> Hit {
    let shown = signature(ctx, executable);
    let mut args = vec![kind_of(ctx, executable), shown.as_str()];
    args.extend_from_slice(rest);
    hit_with(executable, &args)
}
