//! eslint-plugin-formatjs 8.1.1 (MIT): the thirteen rules the preset's i18n scope enables (`i18n-rules.mts`), with
//! what the preset's wrapper (`i18n-plugin.mts`, `i18n-filters.mts`) does to them: its message overrides, a hint after
//! each message, no fixes, no `parseError` report but `no-invalid-icu`'s, the per-rule report filters, and one report
//! per node and rule. Every message rule reads the file's message sites (`messages`) and their parsed ICU trees
//! (`icu`) through `Run`, so a rule only says what it finds in a tree. Options come per file as the JSON setting
//! `formatjs/<rule>.options`, the rule's options array; a file without it does not run the rule. The plugin's
//! `additionalFunctionNames` and `additionalComponentNames` settings come as `formatjs.additionalFunctionNames` and
//! `formatjs.additionalComponentNames`. Where the plugin throws (a tagged template with substitutions in a message
//! property) or a value is one the port does not follow, the file goes back to JavaScript for that rule alone, with a
//! `_HandBack` row that names it.
mod checks;
mod icu;
mod jsx_text;
mod messages;
#[cfg(test)]
mod tests;

use super::Context;
use super::support::view::Node;
use crate::engine::finding::Finding;
use icu::Element;
use messages::Names;
use serde_json::Value as Json;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

pub const RULES: [&str; 13] = [
    "formatjs/enforce-default-message",
    "formatjs/enforce-description",
    "formatjs/enforce-placeholders",
    "formatjs/no-complex-selectors",
    "formatjs/no-invalid-icu",
    "formatjs/no-literal-string-in-jsx",
    "formatjs/no-missing-icu-plural-one-placeholders",
    "formatjs/no-multiple-plurals",
    "formatjs/no-multiple-whitespaces",
    "formatjs/no-offset",
    "formatjs/no-useless-message",
    "formatjs/prefer-full-sentence",
    "formatjs/prefer-pound-in-plural",
];

const HAND_BACK: &str = "_HandBack";
const COUNT_HINT: &str = " Write `#` for the count, as in `one {# item}`.";

/// The hint `i18n-rules.mts` gives each rule, which the preset's wrapper puts after the rule's message.
fn hint(rule: &str) -> &'static str {
    match rule.trim_start_matches("formatjs/") {
        "enforce-default-message" => {
            ". Write the text as a literal, as in `defaultMessage: 'Save changes'`, so extraction can collect it."
        }
        "enforce-description" => {
            ". Say where the message appears, as in `description: 'Button that saves the profile form'`."
        }
        "enforce-placeholders" => {
            " Pass every placeholder a value, as in `formatMessage(descriptor, { name })`, and drop unused values."
        }
        "no-complex-selectors" => ". Split the message so it flattens to at most 20 sentences.",
        "no-invalid-icu" => ". Close every `{`, and give each `plural` and `select` an `other` branch.",
        "no-literal-string-in-jsx" => {
            ". Wrap the text in `<FormattedMessage defaultMessage=\"Save\" description=\"Form button\" />`."
        }
        "no-missing-icu-plural-one-placeholders" | "prefer-pound-in-plural" => COUNT_HINT,
        "no-multiple-plurals" => ". Split it into one message per count.",
        "no-multiple-whitespaces" => ". Use single spaces; layout spacing belongs in the markup.",
        "no-offset" => ". Write each case out, as in `=0 {none} one {# item} other {# items}`.",
        "no-useless-message" => {
            " Use `<FormattedNumber>`, `<FormattedDate>`, `<FormattedTime>` or the matching `intl.format*` call."
        }
        _ => ". Write the whole sentence in one message, and format a unit as `{size, number, ::unit/megabyte}`.",
    }
}

/// `withHintText` of `rule-hints.mts`: the hint after the message, with a full stop between unless either has one.
fn with_hint(text: &str, hint: &str) -> String {
    if hint.starts_with(['.', '!', '?', ':', ';']) {
        return format!("{text}{hint}");
    }
    let trimmed = text.trim_end();
    if trimmed.ends_with(['.', '!', '?', ':', ';']) {
        format!("{trimmed}{hint}")
    } else {
        format!("{trimmed}.{hint}")
    }
}

/// The parsed trees of a file's messages, shared by every rule; the key is the text and `ignoreTag`.
type Trees = HashMap<(String, bool), Rc<Result<Vec<Element>, String>>>;

/// One file's run: the rows found so far, the rules that handed the file back, and the parsed messages.
pub struct Run<'c, 'a, 's> {
    context: &'c mut Context<'a, 's>,
    rows: Vec<(&'static str, u32, u32, String)>,
    reported: HashSet<(&'static str, u32)>,
    refused: Vec<&'static str>,
    trees: Trees,
}

impl Run<'_, '_, '_> {
    /// The message's tree, or the message of the error `parse` throws.
    fn tree(&mut self, text: &str, ignore_tag: bool) -> Rc<Result<Vec<Element>, String>> {
        let key = (text.to_string(), ignore_tag);
        self.trees
            .entry(key)
            .or_insert_with(|| Rc::new(icu::parse(text, ignore_tag)))
            .clone()
    }

    /// Reports the rule's message with the preset's hint, once per node and rule (`reportOncePerNode`).
    fn report(&mut self, rule: &'static str, node: Node, message: &str) {
        if self.reported.insert((rule, node.index)) {
            self.rows
                .push((rule, node.start(), node.end(), with_hint(message, hint(rule))));
        }
    }

    /// Leaves the file to JavaScript for this rule.
    fn refuse(&mut self, rule: &'static str) {
        if !self.refused.contains(&rule) {
            self.refused.push(rule);
        }
    }

    /// The source text of a node, for the filters that read what a report covers.
    fn source(&self, node: Node) -> &str {
        self.context.file.slice(node.start(), node.end())
    }

    fn finish(self) {
        let Run {
            context,
            rows,
            mut refused,
            ..
        } = self;
        for (rule, start, end, message) in rows.into_iter().filter(|(rule, ..)| !refused.contains(rule)) {
            context.report_range(rule, start, Some(end), message);
        }
        if refused.is_empty() {
            return;
        }
        refused.sort_unstable();
        let (file, message) = (context.display().to_string(), refused.join(","));
        let finding = Finding {
            file,
            line: 1,
            column: 1,
            rule: HAND_BACK.into(),
            message,
            symbol: None,
            priority: None,
            arguments: None,
            end: None,
        };
        context.findings.push(finding.into());
    }
}

pub fn options(context: &Context, rule: &str) -> Option<Vec<Json>> {
    match serde_json::from_str(context.setting(&format!("{rule}.options"))?).ok()? {
        Json::Array(list) => Some(list),
        _ => None,
    }
}

fn given_names(context: &Context, key: &str) -> Vec<String> {
    let given: Option<Vec<String>> = context.setting(key).and_then(|text| serde_json::from_str(text).ok());
    given.unwrap_or_default()
}

pub fn check(context: &mut Context) {
    let Some((view, _)) = context.estree else { return };
    let read: &Context = context;
    let given: Vec<(&'static str, Vec<Json>)> = RULES
        .iter()
        .copied()
        .filter(|rule| read.selected.contains(rule))
        .filter_map(|rule| Some((rule, options(read, rule)?)))
        .collect();
    if given.is_empty() {
        return;
    }
    let names = Names {
        functions: given_names(read, "formatjs.additionalFunctionNames"),
        components: given_names(read, "formatjs.additionalComponentNames"),
    };
    let sites = messages::sites(view.nodes(), &names);
    let mut run = Run {
        context,
        rows: Vec::new(),
        reported: HashSet::new(),
        refused: Vec::new(),
        trees: HashMap::new(),
    };
    for (rule, options) in &given {
        let rule = *rule;
        if rule == jsx_text::RULE {
            jsx_text::check(&mut run, view);
        } else {
            checks::check(&mut run, rule, options, &sites);
        }
    }
    run.finish();
}
