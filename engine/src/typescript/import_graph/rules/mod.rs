//! What a cruise finds: every place that breaks a rule, in the order and with the repeats left out as
//! dependency-cruiser reports it.
pub mod links;
mod matching;
mod reaching;
mod report;
#[cfg(test)]
mod tests;
pub mod validate;

use super::config::options::Options;
use super::config::patterns::Patterns;
use super::config::rules::RuleSet;
use super::walk::dependencies::Dependency;
use super::walk::types::Kind;
use super::walk::{Graph, Module};
use links::{Links, Step};
use reaching::Reach;
use serde::Serialize;
use std::path::Path;
use validate::{Broken, BrokenDependency, Validation};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Violation<'g> {
    #[serde(rename = "type")]
    pub kind: &'g str,
    pub from: &'g str,
    pub to: &'g str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unresolved_to: Option<&'g str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dependency_types: Option<&'g [Kind]>,
    pub rule: Broken<'g>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cycle: Option<Vec<Step<'g>>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub via: Option<Vec<Step<'g>>>,
}

/// Whether the options leave the file in the report.
fn is_kept(options: &Options, file: &str) -> Result<bool, String> {
    let included = options.include_only.as_ref().map_or(Ok(true), |only| only.test(file))?;
    Ok(included && !options.exclude.matches(file)?)
}

fn of_dependency<'g>(rules: &RuleSet, module: &'g Module, broken: &BrokenDependency<'g>) -> Vec<Violation<'g>> {
    let dependency = &module.dependencies[broken.index];
    let violation = |rule: &Broken<'g>| {
        let asks = rules.named(rule.name).and_then(|rule| rule.to.circular) == Some(true);
        let cycle = Some(&broken.cycle).filter(|cycle| asks && !cycle.is_empty());
        Violation {
            kind: if cycle.is_some() { "cycle" } else { "dependency" },
            from: &module.source,
            to: &dependency.resolved,
            unresolved_to: Some(&dependency.module),
            dependency_types: Some(&dependency.dependency_types),
            rule: *rule,
            cycle: cycle.cloned(),
            via: None,
        }
    };
    broken.rules.iter().map(violation).collect()
}

/// A rule that asks what a module reaches names each module it reaches, any other rule the module alone.
fn of_module<'g>(rules: &RuleSet, module: &'g Module, rule: Broken<'g>, reach: &Reach<'g>) -> Vec<Violation<'g>> {
    let violation = |kind: &'static str, to: &'g str, via: Option<Vec<Step<'g>>>| Violation {
        kind,
        from: &module.source,
        to,
        unresolved_to: None,
        dependency_types: None,
        rule,
        cycle: None,
        via,
    };
    let asks = rules.named(rule.name).and_then(|rule| rule.to.reachable) == Some(true);
    if reach.reaches.is_empty() || !asks {
        return vec![violation("module", &module.source, None)];
    }
    let reached = reach.reaches.iter().filter(|reaches| reaches.rule == rule.name);
    reached
        .flat_map(|reaches| &reaches.modules)
        .map(|(to, via)| violation("reachability", to, Some(via.clone())))
        .collect()
}

/// The violations of the graph, which is left as it is: `exclude` and `includeOnly` only take out violations here.
pub fn violations<'g>(
    graph: &'g Graph,
    rules: &'g RuleSet,
    options: &Options,
    (patterns, base): (&Patterns, &Path),
) -> Result<Vec<Violation<'g>>, String> {
    let modules = &graph.modules;
    let mut links = Links::new(modules)?;
    let reach = reaching::reach(patterns, &mut links, modules, rules.every())?;
    let validation = Validation::new((rules, modules), (patterns, base), links, options.skips_unused);
    let (mut of_dependencies, mut of_modules) = (Vec::new(), Vec::new());
    for (module, reach) in modules.iter().zip(&reach) {
        if !is_kept(options, &module.source)? {
            continue;
        }
        for broken in validation.of_dependencies(module)? {
            if is_kept(options, &module.dependencies[broken.index].resolved)? {
                of_dependencies.extend(of_dependency(rules, module, &broken));
            }
        }
        for rule in validation.of_module(module, reach)? {
            of_modules.extend(of_module(rules, module, rule, reach));
        }
    }
    of_dependencies.append(&mut of_modules);
    Ok(report::reported(of_dependencies))
}

/// A module of the report.
#[derive(Serialize)]
pub struct Reported<'g> {
    pub source: &'g str,
    pub dependencies: Vec<&'g Dependency>,
}

/// The modules and dependencies that `exclude` and `includeOnly` leave in the report.
pub fn reported_modules<'g>(modules: &'g [Module], options: &Options) -> Result<Vec<Reported<'g>>, String> {
    let mut reported = Vec::new();
    for module in modules {
        if !is_kept(options, &module.source)? {
            continue;
        }
        let mut dependencies = Vec::new();
        for dependency in &module.dependencies {
            if is_kept(options, &dependency.resolved)? {
                dependencies.push(dependency);
            }
        }
        reported.push(Reported {
            source: &module.source,
            dependencies,
        });
    }
    Ok(reported)
}
