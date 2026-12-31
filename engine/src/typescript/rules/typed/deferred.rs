//! Rules of the untyped pass that turn out to need a type. That pass runs every rule as if no type were known and
//! notes which rules asked for one. Only those rules, on only those files, run again where the compiler answers, so
//! a file whose findings no type can change costs no question.
use crate::typescript::rules::{Listed, Reported, Rule, Setting, known};
use std::collections::HashMap;

/// The row that names the rules a file is to be linted with again.
const DEFERRED: &str = "!deferred";

/// The setting of a file that names them for the typed pass.
const SETTING: &str = "deferred-rules=";

pub fn row(display: &str, rules: &[Rule]) -> Vec<Reported> {
    let named = |rule: &Rule| {
        known()
            .find(|(_, known)| std::ptr::fn_addr_eq(*known, *rule))
            .map(|(name, _)| name)
    };
    let names: Vec<&str> = rules.iter().filter_map(named).collect();
    if names.is_empty() {
        Vec::new()
    } else {
        crate::typescript::rules::unparsed(display, DEFERRED, &names.join(","))
    }
}

/// The findings without the rows of deferred rules, and what those rows say by file.
pub fn split(findings: Vec<Reported>) -> (Vec<Reported>, HashMap<String, String>) {
    let (rows, findings): (Vec<Reported>, Vec<Reported>) =
        findings.into_iter().partition(|row| row.finding.rule == DEFERRED);
    (
        findings,
        rows.into_iter()
            .map(|row| (row.finding.file, row.finding.message))
            .collect(),
    )
}

/// The file as the typed pass gets it.
pub fn listed(file: &Listed, names: Option<&String>) -> Listed {
    let mut settings = file.settings.clone();
    settings.extend(names.map(|names| format!("{SETTING}{names}").into()));
    Listed {
        path: file.path.clone(),
        display: file.display.clone(),
        settings,
    }
}

/// The deferred rules of a file, in the order of the rule table.
pub fn rules(settings: &[Setting]) -> Vec<Rule> {
    let Some(names) = settings.iter().find_map(|setting| setting.strip_prefix(SETTING)) else {
        return Vec::new();
    };
    let names: Vec<&str> = names.split(',').collect();
    known()
        .filter(|(name, _)| names.contains(name))
        .map(|(_, rule)| rule)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{listed, row, rules, split};
    use crate::typescript::rules::{Listed, known};

    #[test]
    fn a_deferred_rule_reaches_the_typed_pass_of_its_file() {
        let (_, rule) = known().find(|(name, _)| *name == "no-raw-http-value").expect("rule");
        let (findings, files) = split(row("a.ts", &[rule]));
        assert!(findings.is_empty());
        let file = Listed {
            path: "/p/a.ts".to_string(),
            display: "a.ts".to_string(),
            settings: vec!["x=1".into()],
        };
        let given = listed(&file, files.get("a.ts"));
        let settings: Vec<&str> = given.settings.iter().map(AsRef::as_ref).collect();
        assert_eq!(settings, ["x=1", "deferred-rules=no-raw-http-value"]);
        assert!(
            rules(&given.settings)
                .iter()
                .any(|found| std::ptr::fn_addr_eq(*found, rule))
        );
        assert!(rules(&listed(&file, None).settings).is_empty());
    }
}
