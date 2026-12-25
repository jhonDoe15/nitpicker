//! The eslint-plugin-jsx-a11y-x 0.2.0 rules the React preset enables (MIT), ported with jsx-ast-utils-x 0.1.0 (MIT),
//! the aria-query and axobject-query tables (Apache-2.0) and the `autocomplete-valid` check of axe-core, written
//! from its behaviour. Each runs with the options the preset gives it; JavaScript keeps a rule given other options or
//! `jsx-a11y-x` settings. A rule that meets a value the engine cannot follow exactly hands the file back for that rule
//! alone, with a `_HandBack` row that names it.
mod checks;
mod data;
mod props;
mod traits;

use super::Context;
use super::support::fixes::Fixes;
use super::support::scope::Scopes;
use super::support::view::Node;
use crate::engine::finding::Finding;
use props::value::Unsure;

pub const RULES: [&str; 35] = [
    "jsx-a11y/alt-text",
    "jsx-a11y/anchor-ambiguous-text",
    "jsx-a11y/anchor-has-content",
    "jsx-a11y/anchor-is-valid",
    "jsx-a11y/aria-activedescendant-has-tabindex",
    "jsx-a11y/aria-props",
    "jsx-a11y/aria-proptypes",
    "jsx-a11y/aria-role",
    "jsx-a11y/aria-unsupported-elements",
    "jsx-a11y/autocomplete-valid",
    "jsx-a11y/click-events-have-key-events",
    "jsx-a11y/control-has-associated-label",
    "jsx-a11y/heading-has-content",
    "jsx-a11y/html-has-lang",
    "jsx-a11y/iframe-has-title",
    "jsx-a11y/img-redundant-alt",
    "jsx-a11y/interactive-supports-focus",
    "jsx-a11y/label-has-associated-control",
    "jsx-a11y/media-has-caption",
    "jsx-a11y/mouse-events-have-key-events",
    "jsx-a11y/no-access-key",
    "jsx-a11y/no-aria-hidden-on-focusable",
    "jsx-a11y/no-autofocus",
    "jsx-a11y/no-distracting-elements",
    "jsx-a11y/no-interactive-element-to-noninteractive-role",
    "jsx-a11y/no-noninteractive-element-interactions",
    "jsx-a11y/no-noninteractive-element-to-interactive-role",
    "jsx-a11y/no-noninteractive-tabindex",
    "jsx-a11y/no-redundant-roles",
    "jsx-a11y/no-static-element-interactions",
    "jsx-a11y/prefer-tag-over-role",
    "jsx-a11y/role-has-required-aria-props",
    "jsx-a11y/role-supports-aria-props",
    "jsx-a11y/scope",
    "jsx-a11y/tabindex-no-positive",
];

const HAND_BACK: &str = "_HandBack";

pub type Checked = Result<(), Unsure>;

/// One file's run: the rules it reports for, and the ones that handed the file back.
pub struct Run<'c, 'a, 's> {
    context: &'c mut Context<'a, 's>,
    refused: Vec<&'static str>,
}

impl Run<'_, '_, '_> {
    /// Runs one rule's check on a node, unless the rule is off or has handed the file back.
    pub fn attempt(&mut self, rule: &'static str, check: impl FnOnce(&mut Self) -> Checked) {
        if self.context.selected.contains(&rule) && !self.refused.contains(&rule) && check(self).is_err() {
            self.refused.push(rule);
        }
    }

    /// The file's scopes, for the exceptions that follow a handler to its declaration.
    pub fn scopes(&self) -> Option<&Scopes<'_, '_>> {
        self.context.estree.map(|(_, scopes)| scopes)
    }

    pub fn report(&mut self, rule: &str, node: Node, message: String) {
        self.context.report_range(rule, node.start(), Some(node.end()), message);
    }

    pub fn report_offering(&mut self, rule: &str, node: Node, message: String, fixes: &Fixes) {
        self.context
            .report_fixing(rule, (node.start(), Some(node.end())), message, fixes);
    }
}

pub fn check(context: &mut Context) {
    let Some((view, _)) = context.estree else { return };
    if !RULES.iter().any(|rule| context.selected.contains(rule)) {
        return;
    }
    let mut run = Run {
        context,
        refused: Vec::new(),
    };
    for node in view.nodes() {
        match node.kind() {
            "JSXOpeningElement" => checks::opening(&mut run, node),
            "JSXAttribute" => checks::attribute(&mut run, node),
            "JSXElement" => checks::element(&mut run, node),
            _ => {}
        }
    }
    let Run { context, refused } = run;
    if refused.is_empty() {
        return;
    }
    context
        .findings
        .retain(|reported| !refused.contains(&reported.finding.rule.as_str()));
    let mut names: Vec<&str> = refused;
    names.sort_unstable();
    let finding = Finding {
        file: context.display().to_string(),
        line: 1,
        column: 1,
        rule: HAND_BACK.into(),
        message: names.join(","),
        symbol: None,
        priority: None,
        arguments: None,
        end: None,
    };
    context.findings.push(finding.into());
}
