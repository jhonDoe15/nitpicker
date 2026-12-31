//! Reads the rules of a config as dependency-cruiser normalizes them. The parts the engine does not follow hand the
//! whole cruise to dependency-cruiser: rules about folders, licenses, deprecated packages and instability.
use super::options::{is_set, pattern_text, texts};
use super::rules::{Dependents, From, NOT_IN_ALLOWED, Paths, Rule, RuleSet, To, Via};
use super::safety::{RULE_REPETITIONS, is_accepted};
use serde_json::{Map, Value};

const DEFAULT_SEVERITY: &str = "warn";
const IGNORED: &str = "ignore";
const SEVERITIES: [&str; 4] = ["error", "warn", "info", IGNORED];
const REQUIRED: &str = "required";

type Fields = Map<String, Value>;

fn pattern(value: Option<&Value>) -> Result<Option<String>, String> {
    match value.map(pattern_text).transpose()?.flatten() {
        Some(text) if !is_accepted(&text, RULE_REPETITIONS) || !crate::typescript::js_regex::is_valid(&text, "") => {
            Err(format!("dependency-cruiser refuses the pattern {text:?}"))
        }
        accepted => Ok(accepted),
    }
}

fn paths(fields: &Fields) -> Result<Paths, String> {
    Ok(Paths {
        path: pattern(fields.get("path"))?,
        path_not: pattern(fields.get("pathNot"))?,
    })
}

fn flag(fields: &Fields, name: &str) -> Result<Option<bool>, String> {
    match fields.get(name) {
        None => Ok(None),
        Some(Value::Bool(value)) => Ok(Some(*value)),
        Some(other) => Err(format!("{name}: {other}")),
    }
}

fn listed(fields: &Fields, name: &str) -> Result<Option<Vec<String>>, String> {
    fields.get(name).map(|value| texts(Some(value))).transpose()
}

fn only(fields: &Fields, known: &[&str]) -> Result<(), String> {
    match fields.keys().find(|name| !known.contains(&name.as_str())) {
        Some(unknown) => Err(format!("the restriction {unknown}")),
        None => Ok(()),
    }
}

fn restriction<'r>(rule: &'r Fields, name: &str) -> Result<Option<&'r Fields>, String> {
    match rule.get(name) {
        None => Ok(None),
        Some(Value::Object(fields)) => Ok(Some(fields)),
        Some(_) => Err(format!("{name} that is not an object")),
    }
}

fn from(fields: &Fields) -> Result<From, String> {
    only(fields, &["path", "pathNot", "orphan"])?;
    Ok(From {
        paths: paths(fields)?,
        orphan: flag(fields, "orphan")?,
    })
}

fn number(fields: &Fields, name: &str) -> Result<Option<f64>, String> {
    match fields.get(name) {
        None => Ok(None),
        Some(value) => value.as_f64().map(Some).ok_or_else(|| format!("{name}: {value}")),
    }
}

fn dependents(fields: &Fields) -> Result<Dependents, String> {
    let (less, more) = ("numberOfDependentsLessThan", "numberOfDependentsMoreThan");
    only(fields, &["path", "pathNot", less, more])?;
    Ok(Dependents {
        paths: paths(fields)?,
        less_than: number(fields, less)?,
        more_than: number(fields, more)?,
    })
}

/// `via` or `viaOnly`, with the older `viaSomeNot` or `viaNot` as its `pathNot` unless it has one of its own.
/// dependency-cruiser does not make one pattern of a list under a `pathNot` in the object: it puts commas between the
/// items, or fails when the `from` of the rule has groups. It keeps that config.
fn via(to: &Fields, name: &str, older: &str) -> Result<Option<Via>, String> {
    let mut found = match to.get(name).filter(|value| is_set(value)) {
        None => None,
        Some(Value::Object(fields)) => {
            only(fields, &["path", "pathNot", "dependencyTypes", "dependencyTypesNot"])?;
            if fields.get("pathNot").is_some_and(Value::is_array) {
                return Err(format!("a list as {name}.pathNot"));
            }
            Some(Via {
                paths: paths(fields)?,
                types: listed(fields, "dependencyTypes")?,
                types_not: listed(fields, "dependencyTypesNot")?,
            })
        }
        Some(value) => Some(Via {
            paths: Paths {
                path: pattern(Some(value))?,
                path_not: None,
            },
            ..Via::default()
        }),
    };
    if let Some(not) = to.get(older).filter(|value| is_set(value)) {
        let via = found.get_or_insert_default();
        if via.paths.path_not.is_none() {
            via.paths.path_not = pattern(Some(not))?;
        }
    }
    Ok(found)
}

fn to(fields: &Fields) -> Result<To, String> {
    let known = [
        "path",
        "pathNot",
        "exoticRequire",
        "exoticRequireNot",
        "dependencyTypes",
        "dependencyTypesNot",
        "moreThanOneDependencyType",
        "ancestor",
        "via",
        "viaOnly",
        "viaNot",
        "viaSomeNot",
        "reachable",
        "preCompilationOnly",
        "couldNotResolve",
        "circular",
        "dynamic",
        "exoticallyRequired",
    ];
    only(fields, &known)?;
    let types = listed(fields, "dependencyTypes")?;
    if types.iter().flatten().any(|kind| kind == "deprecated") {
        return Err("the dependency type deprecated".to_string());
    }
    Ok(To {
        paths: paths(fields)?,
        pre_compilation_only: flag(fields, "preCompilationOnly")?,
        could_not_resolve: flag(fields, "couldNotResolve")?,
        circular: flag(fields, "circular")?,
        dynamic: flag(fields, "dynamic")?,
        exotically_required: flag(fields, "exoticallyRequired")?,
        exotic_require: ["exoticRequire", "exoticRequireNot"]
            .iter()
            .any(|name| fields.get(*name).is_some_and(is_set)),
        types,
        types_not: listed(fields, "dependencyTypesNot")?,
        more_than_one_type: flag(fields, "moreThanOneDependencyType")?,
        ancestor: flag(fields, "ancestor")?,
        via: via(fields, "via", "viaSomeNot")?,
        via_only: via(fields, "viaOnly", "viaNot")?,
        reachable: flag(fields, "reachable")?,
    })
}

fn severity(value: Option<&Value>) -> String {
    let given = value.and_then(Value::as_str).unwrap_or(DEFAULT_SEVERITY);
    if SEVERITIES.contains(&given) {
        given.to_string()
    } else {
        DEFAULT_SEVERITY.to_string()
    }
}

/// `needed` are the ends that the rules of this list cannot do without.
fn read(value: &Value, needed: &[&str]) -> Result<Rule, String> {
    let fields = value.as_object().ok_or("a rule that is not an object")?;
    only(
        fields,
        &["name", "severity", "comment", "from", "to", "module", "scope"],
    )?;
    if fields
        .get("scope")
        .is_some_and(|scope| scope.as_str() != Some("module"))
    {
        return Err("a scope other than module".to_string());
    }
    if fields.contains_key("from") && !needed.contains(&"from") {
        return Err("from".to_string());
    }
    if let Some(missing) = needed.iter().find(|end| !fields.contains_key(**end)) {
        return Err(format!("no {missing}"));
    }
    Ok(Rule {
        name: fields
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("unnamed")
            .to_string(),
        severity: severity(fields.get("severity")),
        comment: fields.get("comment").and_then(Value::as_str).map(str::to_string),
        from: restriction(fields, "from")?.map(from).transpose()?,
        to: restriction(fields, "to")?.map(to).transpose()?.unwrap_or_default(),
        module: restriction(fields, "module")?.map(dependents).transpose()?,
    })
}

fn rules(config: &Fields, list: &str) -> Result<Vec<Rule>, String> {
    let Some(value) = config.get(list).filter(|value| is_set(value)) else {
        return Ok(Vec::new());
    };
    let items = value.as_array().ok_or_else(|| format!("{list} that is not a list"))?;
    let read = |item: &Value| {
        let needed: &[&str] = match (list, item.get("module").is_some()) {
            (REQUIRED, _) => &["module", "to"],
            (_, true) => &["module", "from"],
            (_, false) => &["from", "to"],
        };
        read(item, needed).map_err(|reason| {
            let name = item.get("name").and_then(Value::as_str).unwrap_or("without a name");
            format!("the {list} rule {name}: {reason}")
        })
    };
    items.iter().map(read).collect()
}

impl RuleSet {
    pub fn read(config: &Fields) -> Result<RuleSet, String> {
        let reported = |mut rules: Vec<Rule>| {
            rules.retain(|rule| rule.severity != IGNORED);
            rules
        };
        let allowed_severity = severity(config.get("allowedSeverity"));
        let mut allowed = rules(config, "allowed")?;
        for rule in &mut allowed {
            rule.name = NOT_IN_ALLOWED.to_string();
        }
        if allowed_severity == IGNORED {
            allowed.clear();
        }
        Ok(RuleSet {
            forbidden: reported(rules(config, "forbidden")?),
            allowed,
            allowed_severity,
            required: reported(rules(config, REQUIRED)?),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::RuleSet;
    use serde_json::json;

    #[test]
    fn a_list_of_what_a_cycle_leaves_out_is_dependency_cruisers() {
        let read = |path_not: serde_json::Value| {
            let to = json!({ "circular": true, "via": { "pathNot": path_not } });
            let config = json!({ "forbidden": [{ "name": "ring", "from": {}, "to": to }] });
            RuleSet::read(config.as_object().expect("a config")).map(|_| ())
        };
        assert_eq!(read(json!("^a|^b")), Ok(()));
        let reason = "the forbidden rule ring: a list as via.pathNot".to_string();
        assert_eq!(read(json!(["^a", "^b"])), Err(reason));
    }
}
