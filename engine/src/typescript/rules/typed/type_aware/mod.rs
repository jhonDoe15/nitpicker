//! `_TypeAware`: typescript-eslint's rules that need types, as `tsrs_lint` has them, on the program and the checker
//! of the session. They are the rules the linter inside tsrs runs when oxlint starts it, so the findings are the same
//! ones without a second program. The caller names a file's rules in its `type-aware` setting; a file they cannot be
//! answered for as that linter would is handed back to it, rule by rule.
mod guarded;
mod program;

use crate::engine::finding::Finding;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::rules::{Context, Reported};
use program::Programs;
use rustc_hash::FxHashMap;
use std::rc::Rc;
use tsrs_ast::{Kind, SourceFile};
use tsrs_checker::Checker;
use tsrs_compiler::Program;
use tsrs_core::P;
use tsrs_lint::engine::Options;
use tsrs_lint::payload::{ConfiguredRule, deserialize_payload};
use tsrs_lint::protocol::{Diagnostic, Range};
use tsrs_lint::registry::create_rule;
use tsrs_lint::rule::{Listener, Rule, RuleContext, visit_lint_nodes};

/// The rule runs only when `--rules` names it: which rules it stands for is up to each file's setting.
pub const RULE: &str = "_TypeAware";
/// `[{ "name": <rule>, "options": <what oxlint sends its linter> }]`.
const SETTING: &str = "type-aware";
const PREFIX: &str = "@typescript-eslint/";
const UNNECESSARY_ASSERTION: &str = "no-unnecessary-type-assertion";
const HAND_BACK: &str = "_HandBack";
const BYTE_ORDER_MARK: char = '\u{feff}';

/// The rules of each setting met so far. Nearly every file of a project has the same one.
#[derive(Default)]
struct Settings(FxHashMap<String, Rc<Vec<ConfiguredRule>>>);

impl Settings {
    fn rules(&mut self, setting: &str) -> Result<Rc<Vec<ConfiguredRule>>, String> {
        if let Some(known) = self.0.get(setting) {
            return Ok(Rc::clone(known));
        }
        let payload = deserialize_payload(&format!(r#"{{"version":2,"configs":[{{"rules":{setting}}}]}}"#))?;
        let rules = payload.configs.into_iter().flat_map(|config| config.rules).collect();
        let rules = Rc::new(rules);
        self.0.insert(setting.to_string(), Rc::clone(&rules));
        Ok(rules)
    }
}

/// What the rules found on a file, and the names of those that do not take the options they were given.
#[derive(Default)]
struct Answer {
    found: Vec<Diagnostic>,
    refused: Vec<String>,
}

/// One walk of the file for all of its rules, as `tsrs_lint` does it for its own caller.
fn linted(program: &'static Program, checker: &mut Checker, file: P<SourceFile>, asked: &[ConfiguredRule]) -> Answer {
    let mut answer = Answer::default();
    let mut rules: Vec<(&str, Box<dyn Rule>)> = Vec::with_capacity(asked.len());
    for rule in asked {
        match create_rule(rule) {
            Ok(created) => rules.push((&rule.name, created)),
            Err(_) => answer.refused.push(rule.name.clone()),
        }
    }
    let found = &mut answer.found;
    let mut with_rule = |name: &str, found: &mut Vec<Diagnostic>, work: &mut dyn FnMut(&mut RuleContext)| {
        work(&mut RuleContext {
            source_file: file,
            program,
            checker,
            rule_name: name,
            options: Options::default(),
            diagnostics: found,
        });
    };
    for (name, rule) in &mut rules {
        with_rule(name, found, &mut |context| rule.initialize(context));
    }
    let mut listening: FxHashMap<Listener, Rc<[usize]>> = FxHashMap::default();
    visit_lint_nodes(file, &mut |listener, node| {
        let active = listening.entry(listener).or_insert_with(|| {
            let listens =
                |(index, (_, rule)): (usize, &(&str, Box<dyn Rule>))| rule.listens_to(listener).then_some(index);
            rules.iter().enumerate().filter_map(listens).collect()
        });
        for index in active.iter() {
            let (name, rule) = &mut rules[*index];
            let is_assertion = *name == UNNECESSARY_ASSERTION && node.kind() == Kind::NonNullExpression;
            if is_assertion && guarded::follows_skip_guard(file, node) {
                continue;
            }
            with_rule(name, found, &mut |context| rule.visit(listener, node, context));
        }
    });
    answer
}

/// Asks the linked compiler; `None` when the file's rules are to be handed back.
fn answered(types: &mut Types, asked: &[ConfiguredRule]) -> Option<Answer> {
    let path = types.file().to_string();
    let mut programs: Programs = types.take_store();
    let answer = types.session.server.lent(|program, checker| {
        let file = programs.linted_as_root(program, &path)?;
        Some(linted(program, checker, file, asked))
    });
    types.put_store(programs);
    answer?.ok()?
}

fn hand_back(context: &mut Context, rules: impl Iterator<Item = String>) {
    let names: Vec<String> = rules.map(|name| format!("{PREFIX}{name}")).collect();
    if !names.is_empty() {
        let row = Finding {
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
        context.findings.push(row.into());
    }
}

/// oxlint puts the labels of a finding before its range and takes the first for the place of the report, while the
/// range decides which disable directives turn it off.
fn reported(context: &Context, diagnostic: Diagnostic) -> Option<Reported> {
    let range = diagnostic.range?;
    let shown = diagnostic.labeled_ranges.first().map_or(range, |label| label.range);
    let mark = context.file.text.starts_with(BYTE_ORDER_MARK);
    let shift = if mark { BYTE_ORDER_MARK.len_utf8() as u32 } else { 0 };
    let places = |range: Range| [context.place(range.pos + shift), context.place(range.end + shift)];
    let [(line, column), end] = places(shown);
    Some(Reported {
        end: Some(end),
        silenced_over: (shown != range).then(|| places(range)),
        ..Reported::from(Finding {
            file: context.display().to_string(),
            line,
            column,
            rule: format!("{PREFIX}{}", diagnostic.rule?),
            message: diagnostic.message.description,
            symbol: None,
            priority: None,
            arguments: None,
            end: None,
        })
    })
}

pub fn check(context: &mut Context) {
    let Some((setting, types)) = context.setting(SETTING).zip(context.types) else {
        return;
    };
    let mut types = types.borrow_mut();
    if !types.asks_types() {
        return;
    }
    let mut settings: Settings = types.take_store();
    let asked = settings.rules(setting);
    types.put_store(settings);
    let asked = asked.unwrap_or_else(|problem| panic!("the {SETTING} setting does not parse: {problem}"));
    let answer = answered(&mut types, &asked);
    drop(types);
    let Some(answer) = answer else {
        return hand_back(context, asked.iter().map(|rule| rule.name.clone()));
    };
    let found: Vec<Reported> = answer
        .found
        .into_iter()
        .filter_map(|diagnostic| reported(context, diagnostic))
        .collect();
    context.findings.extend(found);
    hand_back(context, answer.refused.into_iter());
}
