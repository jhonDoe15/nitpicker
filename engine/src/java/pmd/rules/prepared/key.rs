//! Identity of a single PMD rule for caching: everything that changes its compiled query or validation,
//! excluding per-module `include` and `exclude` path patterns.
use super::super::{Property, Written};
use rustc_hash::FxHasher;
use std::collections::BTreeMap;
use std::hash::{Hash, Hasher};

pub(super) struct RuleKey {
    name: String,
    xpath: String,
    port: String,
    message: String,
    suppress: String,
    properties: BTreeMap<String, Property>,
    vouch: bool,
}

impl RuleKey {
    pub(super) fn of(rule: &Written) -> RuleKey {
        let Written {
            name,
            xpath,
            port,
            message,
            suppress,
            properties,
            include: _,
            exclude: _,
            vouch,
        } = rule;
        RuleKey {
            name: name.clone(),
            xpath: xpath.clone(),
            port: port.clone(),
            message: message.clone(),
            suppress: suppress.clone(),
            properties: properties.clone(),
            vouch: *vouch,
        }
    }

    pub(super) fn matches(&self, rule: &Written) -> bool {
        let Written {
            name,
            xpath,
            port,
            message,
            suppress,
            properties,
            include: _,
            exclude: _,
            vouch,
        } = rule;
        self.name == *name
            && self.xpath == *xpath
            && self.port == *port
            && self.message == *message
            && self.suppress == *suppress
            && self.properties == *properties
            && self.vouch == *vouch
    }
}

pub(super) fn same_rule(left: &Written, right: &Written) -> bool {
    let Written {
        name,
        xpath,
        port,
        message,
        suppress,
        properties,
        include: _,
        exclude: _,
        vouch,
    } = left;
    *name == right.name
        && *xpath == right.xpath
        && *port == right.port
        && *message == right.message
        && *suppress == right.suppress
        && *properties == right.properties
        && *vouch == right.vouch
}

pub(super) fn hash_rule(rule: &Written) -> u64 {
    let Written {
        name,
        xpath,
        port,
        message,
        suppress,
        properties,
        include: _,
        exclude: _,
        vouch,
    } = rule;
    let mut hasher = FxHasher::default();
    name.hash(&mut hasher);
    xpath.hash(&mut hasher);
    port.hash(&mut hasher);
    message.hash(&mut hasher);
    suppress.hash(&mut hasher);
    properties.hash(&mut hasher);
    vouch.hash(&mut hasher);
    hasher.finish()
}
