//! PMD rules that PMD writes in Java rather than XPath, ported to run on the PMD-shaped tree. A rule list names a
//! port by the PMD class of the rule; the findings go through the same suppressions as the XPath rules.
mod beans;
mod bestpractices;
mod checks;
mod comments;
mod constants;
mod conversions;
pub mod ctx;
mod demeter;
mod design;
mod errorprone;
mod exceptions;
pub mod flow;
mod frameworks;
mod imports;
mod lambdas;
mod logging;
mod loops;
pub(crate) mod message;
mod metrics;
pub(crate) mod naming;
mod performance;
mod properties;
pub(crate) mod redundant;
mod resources;
mod shape;
pub mod suppressions;
mod text;
mod unused;
pub mod usages;
mod values;
mod written;

pub use message::{expanded, formatted};

pub type Port = fn(&ctx::Ctx, &mut Vec<ctx::Hit>);

const PACKAGE: &str = "net.sourceforge.pmd.lang.java.rule.";

/// Why a ported rule cannot run on the engine with the properties a ruleset gives it, if it cannot.
pub fn property_problem(class: &str, properties: &mut dyn Iterator<Item = (&str, &str)>) -> Option<String> {
    let (_, name) = class.strip_prefix(PACKAGE)?.split_once('.')?;
    properties::problem(name, properties)
}

pub fn port(class: &str) -> Option<Port> {
    if class == suppressions::CLASS {
        return Some(suppressions::placeholder);
    }
    let short = class.strip_prefix(PACKAGE)?;
    let (category, name) = short.split_once('.')?;
    if let Some(found) = text::port(name)
        .or_else(|| unused::port(name))
        .or_else(|| exceptions::port(name))
        .or_else(|| checks::port(name))
        .or_else(|| loops::port(name))
        .or_else(|| logging::port(name))
        .or_else(|| flow::port(name))
        .or_else(|| resources::port(name))
        .or_else(|| naming::port(name))
        .or_else(|| shape::port(name))
        .or_else(|| redundant::port(name))
        .or_else(|| lambdas::port(name))
        .or_else(|| imports::port(name))
        .or_else(|| metrics::port(name))
        .or_else(|| comments::port(name))
        .or_else(|| values::port(name))
        .or_else(|| beans::port(name))
        .or_else(|| conversions::port(name))
        .or_else(|| demeter::port(name))
    {
        return Some(found);
    }
    match category {
        "bestpractices" => bestpractices::port(name),
        "errorprone" => errorprone::port(name),
        "performance" | "security" => performance::port(name),
        "design" | "codestyle" | "multithreading" => design::port(name).or_else(|| performance::port(name)),
        _ => None,
    }
}

pub fn hit(node: u32) -> ctx::Hit {
    ctx::Hit {
        node,
        args: Vec::new(),
        message: None,
        place: None,
    }
}

pub fn hit_with(node: u32, args: &[&str]) -> ctx::Hit {
    ctx::Hit {
        args: args.iter().map(ToString::to_string).collect(),
        ..hit(node)
    }
}

pub fn hit_saying(node: u32, message: String) -> ctx::Hit {
    ctx::Hit {
        message: Some(message),
        ..hit(node)
    }
}

/// Of the names before a dot that start at `starts`, the ones PMD's usage resolution ties to no declaration while
/// the tree declares an earlier pattern variable of that name in the same body (a pattern the tree lost to a syntax
/// error decides nothing).
pub fn out_of_scope(
    tree: &super::tree::PmdTree,
    file: &crate::engine::source::SourceFile,
    resolver: &crate::java::types::scope::Resolver,
    starts: &[usize],
) -> std::collections::HashSet<usize> {
    let machine = super::xpath::eval::Machine::new(tree, file, resolver);
    let (properties, usages, flow) = (
        Default::default(),
        std::cell::OnceCell::new(),
        std::cell::OnceCell::new(),
    );
    let ctx = ctx::Ctx {
        tree,
        file,
        machine: &machine,
        properties: &properties,
        usages: &usages,
        flow: &flow,
    };
    let accesses = tree.named.get("VariableAccess").map_or_default(Vec::as_slice);
    let found = ctx.usages();
    let patterns: Vec<u32> = tree
        .named
        .get("VariableId")
        .map_or_default(Vec::as_slice)
        .iter()
        .copied()
        .filter(|variable| ctx.parent(*variable).is_some_and(|owner| ctx.is(owner, "TypePattern")))
        .collect();
    let declared = |access: u32| {
        let name = ctx.text(access, "Name");
        let body = ctx.ancestors(access).find(|at| {
            matches!(
                ctx.name(*at),
                "MethodDeclaration" | "ConstructorDeclaration" | "ClassBody" | "EnumBody" | "RecordBody"
            )
        });
        let Some(body) = body else { return false };
        patterns.iter().any(|variable| {
            *variable > body
                && *variable <= tree.last[body as usize]
                && *variable < access
                && ctx.text(*variable, "Name") == name
        })
    };
    accesses
        .iter()
        .filter(|access| starts.contains(&tree.nodes[**access as usize].start) && found.declaration(**access).is_none())
        .filter(|access| declared(**access))
        .map(|access| tree.nodes[*access as usize].start)
        .collect()
}

pub fn next_sibling(ctx: &ctx::Ctx, node: u32) -> Option<u32> {
    let siblings = ctx.kids(ctx.parent(node)?);
    let at = siblings.iter().position(|sibling| *sibling == node)?;
    siblings.get(at + 1).copied()
}
