use super::OnHere;
use crate::engine::finding::Finding;
use crate::typescript::rules::{Reported, Setting, selected};

fn call(names: &[&str]) -> crate::typescript::rules::Selection {
    selected(Some(&names.iter().map(ToString::to_string).collect::<Vec<_>>()))
}

fn finding(rule: &str) -> Reported {
    Finding {
        file: "a.ts".into(),
        line: 1,
        column: 1,
        rule: rule.into(),
        message: String::new(),
        symbol: None,
        priority: None,
        arguments: None,
        end: None,
    }
    .into()
}

#[test]
fn a_file_that_names_no_rules_gets_every_rule_of_the_call() {
    let call = call(&["no-magic-numbers"]);
    let settings: [Setting; 1] = ["no-magic-numbers.ignore=1".into()];
    assert!(OnHere::of(&settings, &call.names, &call.rules).is_none());
}

#[test]
fn a_rule_that_is_off_for_the_file_does_not_run() {
    let call = call(&["no-magic-numbers", "naming-convention"]);
    let on_here = OnHere::of(&["rules=naming-convention".into()], &call.names, &call.rules).expect("rules");
    assert_eq!(on_here.names, ["naming-convention"]);
    assert_eq!((call.rules.len(), on_here.rules.len()), (2, 1));
}

#[test]
fn a_function_runs_when_one_of_its_rules_is_on_and_reports_only_that_one() {
    let call = call(&["regexp/no-obscure-range", "regexp/no-empty-group"]);
    let on_here = OnHere::of(&["rules=regexp/no-empty-group".into()], &call.names, &call.rules).expect("rules");
    assert_eq!((call.rules.len(), on_here.rules.len()), (1, 1));
    let kept = on_here.kept(vec![
        finding("regexp/no-obscure-range"),
        finding("regexp/no-empty-group"),
        finding("_HandBack"),
    ]);
    let kept: Vec<&str> = kept.iter().map(|row| row.finding.rule.as_str()).collect();
    assert_eq!(kept, ["regexp/no-empty-group", "_HandBack"]);
}

#[test]
fn a_probe_runs_on_a_file_whose_config_has_no_such_rule() {
    let call = call(&["_TypeAware", "no-magic-numbers"]);
    let on_here = OnHere::of(&["rules=".into()], &call.names, &call.typed).expect("rules");
    assert_eq!(on_here.names, ["_TypeAware"]);
    assert_eq!(on_here.rules.len(), 1);
}
