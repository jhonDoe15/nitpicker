//! The graph dependency-cruiser made itself, for a config the engine does not follow: its report is read as if the
//! engine had made it, so the checks are the same either way.
use super::{Comments, Found};
use crate::typescript::import_graph::rules::links::Step;
use crate::typescript::import_graph::rules::validate::Broken;
use crate::typescript::import_graph::rules::{Reported, Violation};
use crate::typescript::import_graph::walk::dependencies::Dependency;
use crate::typescript::import_graph::walk::types::Kind;
use serde::{Deserialize, Deserializer};
use serde_json::Value;
use std::path::Path;

#[derive(Deserialize)]
struct Module {
    source: String,
    #[serde(default)]
    dependencies: Vec<Dependency>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReadStep {
    name: String,
    #[serde(default)]
    dependency_types: Vec<Kind>,
}

/// The steps of a way, or none when one of them has no name: what the rule forbids is still a finding then, told by its
/// two ends.
fn named_steps<'de, D: Deserializer<'de>>(reader: D) -> Result<Option<Vec<ReadStep>>, D::Error> {
    Ok(serde_json::from_value(Value::deserialize(reader)?).ok())
}

#[derive(Deserialize)]
struct Rule {
    name: String,
    severity: String,
}

#[derive(Deserialize)]
struct ReadViolation {
    #[serde(rename = "type", default)]
    kind: String,
    from: String,
    to: String,
    rule: Rule,
    #[serde(default, deserialize_with = "named_steps")]
    cycle: Option<Vec<ReadStep>>,
    via: Option<Vec<ReadStep>>,
}

#[derive(Deserialize)]
struct RuleUsed {
    name: String,
    comment: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct RuleSetUsed {
    forbidden: Vec<RuleUsed>,
    required: Vec<RuleUsed>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    violations: Vec<ReadViolation>,
    #[serde(default)]
    rule_set_used: RuleSetUsed,
}

#[derive(Deserialize)]
pub struct Cruised {
    modules: Vec<Module>,
    summary: Summary,
}

fn step(read: &ReadStep) -> Step<'_> {
    Step {
        name: &read.name,
        dependency_types: &read.dependency_types,
    }
}

fn reported(module: &Module) -> Reported<'_> {
    Reported {
        source: &module.source,
        dependencies: module.dependencies.iter().collect(),
    }
}

fn steps(steps: Option<&Vec<ReadStep>>) -> Option<Vec<Step<'_>>> {
    steps.map(|steps| steps.iter().map(step).collect())
}

fn violation(read: &ReadViolation) -> Violation<'_> {
    Violation {
        kind: &read.kind,
        from: &read.from,
        to: &read.to,
        unresolved_to: None,
        dependency_types: None,
        rule: Broken {
            severity: &read.rule.severity,
            name: &read.rule.name,
        },
        cycle: steps(read.cycle.as_ref()),
        via: steps(read.via.as_ref()),
    }
}

impl Cruised {
    pub fn read(file: &Path) -> Result<Cruised, String> {
        let text = std::fs::read_to_string(file)
            .map_err(|problem| format!("cannot read the report of dependency-cruiser: {problem}"))?;
        serde_json::from_str(&text)
            .map_err(|problem| format!("the report of dependency-cruiser has another form: {problem}"))
    }

    pub fn found(&self) -> Found<'_> {
        let RuleSetUsed { forbidden, required } = &self.summary.rule_set_used;
        let comments: Comments = forbidden
            .iter()
            .chain(required)
            .filter_map(|rule| Some((rule.name.as_str(), rule.comment.as_deref()?)))
            .collect();
        Found {
            modules: self.modules.iter().map(reported).collect(),
            violations: self.summary.violations.iter().map(violation).collect(),
            comments,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Cruised;

    #[test]
    fn reads_what_dependency_cruiser_writes() {
        let text = r#"{"modules":[{"source":"a.ts","valid":false,"dependencies":[{"module":"./b","moduleSystem":"es6",
            "dynamic":false,"exoticallyRequired":false,"dependencyTypes":["local"],"resolved":"b.ts","instability":0,
            "valid":true}]},{"source":"b.ts"}],"summary":{"totalCruised":2,"violations":[{"type":"cycle","from":"a.ts",
            "to":"b.ts","rule":{"severity":"error","name":"no-cycle"},"cycle":[
            {"name":"b.ts","dependencyTypes":["local"]},
            {"name":"a.ts","dependencyTypes":["local"]}]}],"ruleSetUsed":{"forbidden":[
            {"name":"no-cycle","comment":"No."},{"name":"other"}]}}}"#;
        let cruised: Cruised = serde_json::from_str(text).expect("a report");
        let found = cruised.found();
        assert_eq!(found.modules[0].dependencies[0].resolved, "b.ts");
        assert!(found.modules[1].dependencies.is_empty());
        let names = found.violations[0].cycle.iter().flatten().map(|step| step.name);
        assert_eq!(names.collect::<Vec<_>>(), ["b.ts", "a.ts"]);
        assert_eq!(found.comments.get("no-cycle"), Some(&"No."));
        assert_eq!(found.comments.len(), 1);
    }

    #[test]
    fn keeps_a_violation_whose_cycle_has_a_step_without_a_name() {
        for cycle in ["[{}]", r#"["a.ts"]"#, "null", "3"] {
            let text = format!(
                r#"{{"modules":[],"summary":{{"violations":[{{"type":"cycle","from":"a.ts","to":"b.ts",
                "rule":{{"severity":"error","name":"no-cycle"}},"cycle":{cycle}}}]}}}}"#
            );
            let cruised: Cruised = serde_json::from_str(&text).expect("a report");
            let found = cruised.found();
            assert_eq!(found.violations[0].to, "b.ts");
            assert!(found.violations[0].cycle.is_none(), "{cycle}");
        }
    }
}
