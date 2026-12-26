//! Rules of `eslint-plugin-react-hooks` 7.1.1 on the shared parse, reported under their plugin names; the preset
//! adds its hints when it replays them. A file is handed back to the ESLint rule (`_HandBack`) where the plugin
//! would throw or run out of stack, so ESLint answers for it as before.
mod exhaustive_deps;
mod rules_of_hooks;
mod scopes;

use super::Context;
use crate::engine::finding::Finding;
use crate::typescript::rules::support::fixes::{Fixes, Suggestion};
use scopes::Tree;

pub const RULES: &[&str] = &[rules_of_hooks::RULE, exhaustive_deps::RULE];

const HAND_BACK: &str = "_HandBack";

fn hand_back(context: &mut Context, rule: &str) {
    let file = context.display().to_string();
    let finding = Finding {
        file,
        line: 1,
        column: 1,
        rule: HAND_BACK.into(),
        message: rule.to_string(),
        symbol: None,
        priority: None,
        arguments: None,
        end: None,
    };
    context.findings.push(finding.into());
}

pub fn check(context: &mut Context) {
    let tree = Tree {
        module: !context.file.path.ends_with(".cjs"),
    };
    if context.selected.contains(&rules_of_hooks::RULE) {
        match rules_of_hooks::reports(context, tree) {
            Some(reports) => {
                let file = context.file.path.to_string();
                for report in reports {
                    let exempt = rules_of_hooks::exemptions::exemption(report.node, &report.message, &file);
                    let conditions = exempt
                        .map(|kind| (rules_of_hooks::exemptions::CONDITION.to_string(), kind.to_string()))
                        .into_iter()
                        .collect();
                    context.report_when(
                        rules_of_hooks::RULE,
                        report.node.start(),
                        Some(report.node.end()),
                        report.message,
                        conditions,
                    );
                }
            }
            None => hand_back(context, rules_of_hooks::RULE),
        }
    }
    if context.selected.contains(&exhaustive_deps::RULE) {
        match exhaustive_deps::reports(context, tree) {
            Some(reports) => {
                for report in reports {
                    let suggest = report
                        .suggest
                        .into_iter()
                        .map(|(desc, edits)| described(desc, edits))
                        .collect();
                    let fixes = Fixes {
                        fix: Vec::new(),
                        suggest,
                    };
                    context.report_fixing(
                        exhaustive_deps::RULE,
                        (report.start, Some(report.end)),
                        report.message,
                        &fixes,
                    );
                }
            }
            None => hand_back(context, exhaustive_deps::RULE),
        }
    }
}

/// A suggestion the rule describes by its text rather than a message id: no id, its `desc` as the only `data`.
fn described(desc: String, edits: Vec<crate::typescript::rules::support::fixes::Edit>) -> Suggestion {
    Suggestion {
        message_id: String::new(),
        data: Some(vec![("desc".to_string(), desc)]),
        edits,
    }
}
