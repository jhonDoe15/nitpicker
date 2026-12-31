//! Ports of PMD's rules that count: complexity, size, parameters, imports, public members, nested `if`s and the
//! statements of a switch, each with the limit a ruleset sets.
mod classes;
mod cognitive;
mod counts;
mod cyclomatic;
mod ncss;
mod npath;

pub use classes::grouped;

use super::Port;
use super::ctx::{Ctx, Hit, TYPE_DECLARATIONS};
use super::hit_with;
use super::message::signature;
use super::properties::{limit, options_in};

type Limit = (&'static str, i64);

pub fn port(class: &str) -> Option<Port> {
    Some(match class {
        "CyclomaticComplexityRule" => cyclomatic::cyclomatic_complexity,
        "NcssCountRule" => ncss::ncss_count,
        "CognitiveComplexityRule" => cognitive::cognitive_complexity,
        "NPathComplexityRule" => npath::npath_complexity,
        "ExcessiveParameterListRule" => counts::excessive_parameter_list,
        "ExcessiveImportsRule" => counts::excessive_imports,
        "ExcessivePublicCountRule" => counts::excessive_public_count,
        "SwitchDensityRule" => counts::switch_density,
        "AvoidDeeplyNestedIfStmtsRule" => counts::avoid_deeply_nested_ifs,
        "CouplingBetweenObjectsRule" => classes::coupling_between_objects,
        "GodClassRule" => classes::god_class,
        "DataClassRule" => classes::data_class,
        _ => return None,
    })
}

fn has_option(ctx: &Ctx, property: &str, wanted: &str) -> bool {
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
