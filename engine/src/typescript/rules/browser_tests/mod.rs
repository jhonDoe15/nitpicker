//! The eslint-plugin-cypress 7.1.0 and eslint-plugin-playwright 2.12.2 rules the preset enables on test files, both
//! MIT, with the hints the preset adds to their messages and the gates it puts in front of them: the Playwright rules
//! run on a file that imports Playwright, the Cypress rules on a file that leaves `cy` to the global scope. The setting
//! `cypress/declared-cy` says the file's configuration declares `cy` a global, which the scope manager then resolves.
mod cypress;
mod playwright;

use super::Context;
use super::support::scope::Scopes;
use super::support::view::{Node, View};

pub const RULES: [&str; 8] = [
    "cypress/no-assigning-return-values",
    "cypress/no-async-tests",
    "cypress/no-pause",
    "playwright/missing-playwright-await",
    "playwright/no-element-handle",
    "playwright/no-networkidle",
    "playwright/no-page-pause",
    "playwright/prefer-web-first-assertions",
];

const PLAYWRIGHT_MODULES: [&str; 2] = ["@playwright/", "playwright/"];

pub struct Found<'s> {
    selected: &'s [&'static str],
    rows: Vec<(&'static str, u32, u32, String)>,
}

impl Found<'_> {
    pub fn wants(&self, rule: &str) -> bool {
        self.selected.contains(&rule)
    }

    /// A report on a node, with the hint the preset adds after the plugin's message.
    pub fn report(&mut self, rule: &'static str, at: Node, message: &str, hint: &str) {
        if self.wants(rule) {
            self.rows.push((rule, at.start(), at.end(), format!("{message}{hint}")));
        }
    }
}

/// `importsPlaywright`: a top-level import from `@playwright/...`, `playwright` or `playwright/...`.
fn imports_playwright(program: Node) -> bool {
    program
        .nodes("body")
        .into_iter()
        .filter(|statement| statement.is("ImportDeclaration"))
        .any(|import| {
            let source = import.node("source").and_then(|source| source.text("value"));
            source.is_some_and(|source| {
                source == "playwright" || PLAYWRIGHT_MODULES.iter().any(|head| source.starts_with(head))
            })
        })
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let selected: Vec<&'static str> = RULES
        .iter()
        .copied()
        .filter(|rule| context.selected.contains(rule))
        .collect();
    let mut found = Found {
        selected: &selected,
        rows: Vec::new(),
    };
    let declared = context.setting("cypress/declared-cy").is_some();
    run(view, scopes, declared, &mut found);
    for (rule, start, end, message) in found.rows {
        context.report_range(rule, start, Some(end), message);
    }
}

fn run(view: &View, scopes: &Scopes, declared: bool, found: &mut Found) {
    let wanted = |namespace: &str| found.selected.iter().any(|rule| rule.starts_with(namespace));
    let playwright = wanted("playwright/") && imports_playwright(view.program());
    let cypress = wanted("cypress/") && !declared && !scopes.through("cy").is_empty();
    if playwright {
        playwright::check(view, scopes, found);
    }
    if cypress {
        cypress::check(view, found);
    }
}
