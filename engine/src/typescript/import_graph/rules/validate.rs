//! Which rules a module and each of its dependencies break.
use super::links::{Links, Step};
use super::matching::{Bound, Ends, groups};
use super::reaching::Reach;
use crate::typescript::import_graph::config::patterns::Patterns;
use crate::typescript::import_graph::config::rules::{Dependents, NOT_IN_ALLOWED, Paths, Rule, RuleSet};
use crate::typescript::import_graph::walk::Module;
use serde::Serialize;
use std::cell::{OnceCell, RefCell};
use std::collections::{HashMap, HashSet};
use std::path::Path;

type Answer = Result<bool, String>;

/// The rule a violation names.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Broken<'g> {
    pub severity: &'g str,
    pub name: &'g str,
}

/// A dependency that breaks rules: where it stands in its module, the rules, and its way back when one asks for it.
pub struct BrokenDependency<'g> {
    pub index: usize,
    pub rules: Vec<Broken<'g>>,
    pub cycle: Vec<Step<'g>>,
}

pub fn severity_order(severity: &str) -> i32 {
    match severity {
        "error" => 1,
        "warn" => 2,
        "info" => 3,
        "ignore" => 4,
        _ => -1,
    }
}

/// The rules of one kind: those about modules, or those about dependencies.
struct Kind<'g> {
    allowed: Vec<&'g Rule>,
    forbidden: Vec<&'g Rule>,
}

impl<'g> Kind<'g> {
    fn new(rules: &'g RuleSet, about_modules: bool) -> Kind<'g> {
        let of = |rules: &'g [Rule]| {
            rules
                .iter()
                .filter(|rule| rule.is_about_modules() == about_modules)
                .collect()
        };
        Kind {
            allowed: of(&rules.allowed),
            forbidden: of(&rules.forbidden),
        }
    }
}

pub struct Validation<'a, 'g> {
    rules: &'g RuleSet,
    patterns: &'a Patterns,
    base: &'a Path,
    links: RefCell<Links<'g>>,
    looks_for_cycles: bool,
    of_modules: Kind<'g>,
    of_dependencies: Kind<'g>,
    dependents: HashMap<&'g str, Vec<&'g str>>,
}

/// The modules that depend on each target, each named once per module.
fn dependents(modules: &[Module]) -> HashMap<&str, Vec<&str>> {
    let mut dependents: HashMap<&str, Vec<&str>> = HashMap::new();
    for module in modules {
        let targets: HashSet<&str> = module.dependencies.iter().map(|to| to.resolved.as_str()).collect();
        for target in targets {
            dependents.entry(target).or_default().push(&module.source);
        }
    }
    dependents
}

fn sorted(mut broken: Vec<Broken>) -> Vec<Broken> {
    broken.sort_by_key(|rule| severity_order(rule.severity));
    broken
}

impl<'a, 'g> Validation<'a, 'g> {
    pub fn new(
        (rules, modules): (&'g RuleSet, &'g [Module]),
        (patterns, base): (&'a Patterns, &'a Path),
        links: Links<'g>,
        skips_unused: bool,
    ) -> Validation<'a, 'g> {
        let mut ours = rules.forbidden.iter().chain(&rules.allowed);
        Validation {
            rules,
            patterns,
            base,
            links: RefCell::new(links),
            looks_for_cycles: !skips_unused || ours.any(|rule| rule.to.circular.is_some()),
            of_modules: Kind::new(rules, true),
            of_dependencies: Kind::new(rules, false),
            dependents: dependents(modules),
        }
    }

    fn not_allowed(&self) -> Broken<'g> {
        Broken {
            severity: &self.rules.allowed_severity,
            name: NOT_IN_ALLOWED,
        }
    }

    fn fits(&self, paths: &Paths, text: &str) -> Answer {
        Ends::new(self.patterns, paths, &[]).fits(text)
    }

    fn is_wanted_orphan(&self, rule: &Rule, module: &Module) -> Answer {
        let Some(wanted) = rule.orphan() else {
            return Ok(false);
        };
        let orphan = module.dependencies.is_empty() && !self.dependents.contains_key(module.source.as_str());
        Ok(orphan == wanted
            && rule
                .sources()
                .map_or(Ok(true), |from| self.fits(from, &module.source))?)
    }

    fn is_reached(&self, rule: &Rule, module: &Module, reach: &Reach) -> Answer {
        let known = reach
            .reached
            .iter()
            .find(|known| known.rule == rule.name && Some(known.value) == rule.to.reachable);
        let Some(known) = known else {
            return Ok(false);
        };
        let groups = groups(self.patterns, rule.sources(), known.from)?;
        Ends::new(self.patterns, &rule.to.paths, &groups).fits(&module.source)
    }

    fn reaches(&self, rule: &Rule, reach: &Reach) -> Answer {
        if rule.to.reachable.is_none() {
            return Ok(false);
        }
        let ends = Ends::new(self.patterns, &rule.to.paths, &[]);
        for reaches in reach.reaches.iter().filter(|reaches| reaches.rule == rule.name) {
            for (target, _) in &reaches.modules {
                if ends.fits(target)? {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    /// A bound of 0 is none, as in dependency-cruiser.
    fn has_dependents(&self, rule: &Rule, limits: &Dependents, module: &Module) -> Answer {
        if limits.less_than.is_none() && limits.more_than.is_none() || !self.fits(&limits.paths, &module.source)? {
            return Ok(false);
        }
        let mut count = 0.0;
        for dependent in self.dependents.get(module.source.as_str()).into_iter().flatten() {
            if rule.sources().map_or(Ok(true), |from| self.fits(from, dependent))? {
                count += 1.0;
            }
        }
        let bound = |limit: Option<f64>| limit.filter(|limit| *limit != 0.0);
        Ok(bound(limits.less_than).is_none_or(|less| count < less)
            && bound(limits.more_than).is_none_or(|more| count > more))
    }

    fn is_about(&self, rule: &Rule, module: &Module, reach: &Reach) -> Answer {
        Ok(self.is_wanted_orphan(rule, module)?
            || self.is_reached(rule, module, reach)?
            || self.reaches(rule, reach)?
            || match &rule.module {
                Some(limits) => self.has_dependents(rule, limits, module)?,
                None => false,
            })
    }

    fn lacks_required(&self, rule: &Rule, module: &Module, reach: &Reach) -> Answer {
        let Some(required) = &rule.module else {
            return Ok(false);
        };
        if !self.fits(&required.paths, &module.source)?
            || (rule.to.reachable == Some(true) && self.reaches(rule, reach)?)
        {
            return Ok(false);
        }
        let groups = groups(self.patterns, Some(&required.paths), &module.source)?;
        let ends = Ends::new(self.patterns, &rule.to.paths, &groups);
        if ends.is_named(&module.source)? {
            return Ok(false);
        }
        for dependency in &module.dependencies {
            if ends.is_named(&dependency.resolved)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// The rules the module itself breaks.
    pub fn of_module(&self, module: &Module, reach: &Reach) -> Result<Vec<Broken<'g>>, String> {
        let mut broken = Vec::new();
        let mut is_allowed = self.of_modules.allowed.is_empty();
        for rule in &self.of_modules.allowed {
            is_allowed = is_allowed || self.is_about(rule, module, reach)?;
        }
        if !is_allowed {
            broken.push(self.not_allowed());
        }
        for rule in &self.of_modules.forbidden {
            if self.is_about(rule, module, reach)? {
                broken.push(named(rule));
            }
        }
        for rule in &self.rules.required {
            if self.lacks_required(rule, module, reach)? {
                broken.push(named(rule));
            }
        }
        Ok(sorted(broken))
    }

    fn bound(&self, rules: &[&'g Rule], module: &Module) -> Result<Vec<Bound<'g>>, String> {
        let bound = rules.iter().map(|rule| Bound::new(self.patterns, rule, &module.source));
        bound.filter_map(Result::transpose).collect()
    }

    /// The dependencies of the module that break rules.
    pub fn of_dependencies(&self, module: &'g Module) -> Result<Vec<BrokenDependency<'g>>, String> {
        let allowed = self.bound(&self.of_dependencies.allowed, module)?;
        let forbidden = self.bound(&self.of_dependencies.forbidden, module)?;
        let needs_allowed = !self.of_dependencies.allowed.is_empty();
        let context = (self.patterns, self.base);
        let mut found = Vec::new();
        for (index, dependency) in module.dependencies.iter().enumerate() {
            let known = OnceCell::new();
            let cycle = || {
                let look = || self.links.borrow_mut().cycle(&module.source, &dependency.resolved);
                if self.looks_for_cycles {
                    known.get_or_init(look).clone()
                } else {
                    Vec::new()
                }
            };
            let edge = (module.source.as_str(), dependency);
            let mut rules = Vec::new();
            let mut is_allowed = !needs_allowed;
            for rule in &allowed {
                is_allowed = is_allowed || rule.is_about(context, edge, &cycle)?;
            }
            if !is_allowed {
                rules.push(self.not_allowed());
            }
            for bound in &forbidden {
                if bound.is_about(context, edge, &cycle)? {
                    rules.push(named(bound.rule));
                }
            }
            if !rules.is_empty() {
                let asks = |rule: &Broken| self.rules.named(rule.name).and_then(|rule| rule.to.circular) == Some(true);
                let cycle = if rules.iter().any(asks) { cycle() } else { Vec::new() };
                found.push(BrokenDependency {
                    index,
                    rules: sorted(rules),
                    cycle,
                });
            }
        }
        Ok(found)
    }
}

fn named(rule: &Rule) -> Broken<'_> {
    Broken {
        severity: &rule.severity,
        name: &rule.name,
    }
}
