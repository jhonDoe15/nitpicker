//! The rules of a cruise, normalized.

/// The name every violation of the `allowed` rules goes by.
pub const NOT_IN_ALLOWED: &str = "not-in-allowed";

/// The files one end of a rule is about.
#[derive(Clone, Default)]
pub struct Paths {
    pub path: Option<String>,
    pub path_not: Option<String>,
}

#[derive(Default)]
pub struct From {
    pub paths: Paths,
    pub orphan: Option<bool>,
}

/// What a cycle has to lead through.
#[derive(Default)]
pub struct Via {
    pub paths: Paths,
    pub types: Option<Vec<String>>,
    pub types_not: Option<Vec<String>>,
}

#[derive(Default)]
pub struct To {
    pub paths: Paths,
    pub pre_compilation_only: Option<bool>,
    pub could_not_resolve: Option<bool>,
    pub circular: Option<bool>,
    pub dynamic: Option<bool>,
    pub exotically_required: Option<bool>,
    /// A name `require` goes by, which the engine only reads configs without.
    pub exotic_require: bool,
    pub types: Option<Vec<String>>,
    pub types_not: Option<Vec<String>>,
    pub more_than_one_type: Option<bool>,
    pub ancestor: Option<bool>,
    pub via: Option<Via>,
    pub via_only: Option<Via>,
    pub reachable: Option<bool>,
}

#[derive(Default)]
pub struct Dependents {
    pub paths: Paths,
    pub less_than: Option<f64>,
    pub more_than: Option<f64>,
}

pub struct Rule {
    pub name: String,
    pub severity: String,
    pub comment: Option<String>,
    /// Only a required rule goes without.
    pub from: Option<From>,
    pub to: To,
    /// What a rule about dependents, or a required one, says of the module itself.
    pub module: Option<Dependents>,
}

#[derive(Default)]
pub struct RuleSet {
    pub forbidden: Vec<Rule>,
    pub allowed: Vec<Rule>,
    pub allowed_severity: String,
    pub required: Vec<Rule>,
}

impl Rule {
    /// The files the rule starts at: those of `from`, or for a required rule those of the module.
    pub fn sources(&self) -> Option<&Paths> {
        let module = self.module.as_ref().map(|module| &module.paths);
        self.from.as_ref().map(|from| &from.paths).or(module)
    }

    pub fn orphan(&self) -> Option<bool> {
        self.from.as_ref()?.orphan
    }

    /// Whether the rule is about a module, not about each of its dependencies.
    pub fn is_about_modules(&self) -> bool {
        self.module.is_some() || self.orphan().is_some() || self.to.reachable.is_some()
    }
}

impl RuleSet {
    pub fn every(&self) -> impl Iterator<Item = &Rule> {
        self.forbidden.iter().chain(&self.allowed).chain(&self.required)
    }

    /// The rule a violation names, which is never one of the allowed ones.
    pub fn named(&self, name: &str) -> Option<&Rule> {
        self.forbidden
            .iter()
            .chain(&self.required)
            .find(|rule| rule.name == name)
    }
}
