//! The eslint-plugin-regexp 3.1.1 rules (MIT), on a regexpp-shaped tree of each regular expression the file writes.
mod analysis;
pub mod ast;
mod automata;
mod checks;
mod run;
mod source;
mod usage;

use super::support::static_value::calls::take_unsure;
use super::{Context, Reported};
use crate::engine::finding::Finding;
use crate::typescript::rules::support::view::Node;
use analysis::Flags;
use analysis::cache::Analysis;
use run::Run;
use source::Source;
use source::calls::{Globals, regexp_calls};
use source::values::{dereference_owned, is_regex_literal, string_if_constant};

pub const RULES: [&str; 36] = [
    "regexp/confusing-quantifier",
    "regexp/no-contradiction-with-assertion",
    "regexp/no-dupe-characters-character-class",
    "regexp/no-dupe-disjunctions",
    "regexp/no-empty-alternative",
    "regexp/no-empty-capturing-group",
    "regexp/no-empty-group",
    "regexp/no-empty-lookarounds-assertion",
    "regexp/no-escape-backspace",
    "regexp/no-extra-lookaround-assertions",
    "regexp/no-lazy-ends",
    "regexp/no-misleading-capturing-group",
    "regexp/no-missing-g-flag",
    "regexp/no-obscure-range",
    "regexp/no-optional-assertion",
    "regexp/no-potentially-useless-backreference",
    "regexp/no-super-linear-backtracking",
    "regexp/no-trivially-nested-assertion",
    "regexp/no-trivially-nested-quantifier",
    "regexp/no-useless-assertions",
    "regexp/no-useless-backreference",
    "regexp/no-useless-character-class",
    "regexp/no-useless-dollar-replacements",
    "regexp/no-useless-flag",
    "regexp/no-useless-lazy",
    "regexp/no-useless-non-capturing-group",
    "regexp/no-useless-quantifier",
    "regexp/no-useless-range",
    "regexp/no-useless-set-operand",
    "regexp/no-useless-string-literal",
    "regexp/no-useless-two-nums-quantifier",
    "regexp/no-zero-quantifier",
    "regexp/optimal-lookaround-quantifier",
    "regexp/optimal-quantifier-concatenation",
    "regexp/prefer-predefined-assertion",
    "regexp/simplify-set-operations",
];

/// The row that hands a file's regexp rules back to the plugin, named by its message (comma-separated): the plugin
/// reads a lone surrogate, or throws on a backreference to more than one group or on a `regexp/allowed-ranges`
/// setting, or the engine knows no set for a property of strings, or finds no value where eslint-utils would, or oxc
/// refuses a count past 2^53 - 1, or the pattern nests too deep to walk. The file's other rules keep their answers.
const HAND_BACK: &str = "_HandBack";

/// A regular expression the plugin visits: the literal or `RegExp` call that makes it, its pattern when known, its
/// flags when known (`flagsString`), and the node that gives the flags.
pub struct Found<'v> {
    pub node: Node<'v>,
    pub source: Option<Source<'v>>,
    pub flags: Option<String>,
    pub flags_node: Option<Node<'v>>,
}

/// `buildRegexpVisitor`: the `RegExp` calls first, then every literal no call owns.
pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    if !RULES.iter().any(|rule| context.selected.contains(rule)) {
        return;
    }
    let obscure = context.selected.contains(&"regexp/no-obscure-range");
    if obscure && checks::classes::allowed_ranges(context.setting("regexp/allowed-ranges")).is_none() {
        return refuse(context);
    }
    take_unsure();
    let globals = Globals::of(context.setting("regexp/globals"));
    let mut owned = Vec::new();
    let mut found = Vec::new();
    for call in regexp_calls(context.semantic, scopes, &globals) {
        let arguments = call.nodes("arguments");
        let Some(pattern) = arguments.first().filter(|pattern| !pattern.is("SpreadElement")) else {
            continue;
        };
        let Ok(source) = Source::of_expression(scopes, *pattern) else {
            return refuse(context);
        };
        if let Some(source) = &source {
            owned.extend(source.owned_literals().iter().map(|literal| literal.start()));
        }
        let (flags, flags_node) = match arguments.get(1) {
            Some(flags) if flags.is("SpreadElement") => (None, None),
            Some(flags) => {
                let node = dereference_owned(scopes, *flags);
                (string_if_constant(scopes, node), Some(node))
            }
            None => match source.as_ref().and_then(|source| source.regexp.as_ref()) {
                Some((flags, owner)) => (Some(flags.clone()), *owner),
                None => (Some(String::new()), None),
            },
        };
        found.push(Found {
            node: call,
            source,
            flags,
            flags_node,
        });
    }
    if take_unsure() {
        return refuse(context);
    }
    for literal in view
        .nodes()
        .filter(|node| is_regex_literal(*node) && !owned.contains(&node.start()))
    {
        if let Some(source) = Source::of_literal(literal) {
            let flags = source
                .regexp
                .as_ref()
                .map(|(flags, _)| flags.clone())
                .unwrap_or_default();
            found.push(Found {
                node: literal,
                source: Some(source),
                flags: Some(flags),
                flags_node: Some(literal),
            });
        }
    }
    let mut parsed = Vec::with_capacity(found.len());
    for regexp in &found {
        let pattern = match &regexp.source {
            Some(source) => match verify(
                context,
                regexp.node,
                source,
                regexp.flags.as_deref().unwrap_or_default(),
            ) {
                Ok(pattern) => pattern,
                Err(()) => return refuse(context),
            },
            None => None,
        };
        parsed.push(pattern);
    }
    if !checks::usage::check(context, &found, &parsed, &globals.names) {
        refuse(context);
    }
}

/// Runs the rules on one pattern: the parsed pattern, `None` when it does not parse, `Err` when the file goes back to
/// ESLint.
fn verify(context: &mut Context, regexp: Node, source: &Source, flags: &str) -> Result<Option<ast::Pattern>, ()> {
    let flags = Flags::of(flags);
    if nesting(&source.value, flags.unicode_sets) > MAX_NESTING {
        return Err(());
    }
    let Some(pattern) = ast::parse(&source.value, flags.unicode, flags.unicode_sets) else {
        return if negated_strings(&source.value, flags) || huge_count(&source.value) {
            Err(())
        } else {
            Ok(None)
        };
    };
    if pattern
        .nodes
        .iter()
        .any(|node| node.kind == ast::Kind::Backreference && node.resolved.len() > 1)
    {
        return Err(());
    }
    let analysis = Analysis::new(&pattern, flags);
    let mut run = Run {
        pattern: &pattern,
        flags,
        source,
        context,
        regexp,
        refused: false,
        analysis,
    };
    checks::check(&mut run);
    if run.refused || run.analysis.refused.get() {
        Err(())
    } else {
        Ok(Some(pattern))
    }
}

pub const MAX_NESTING: usize = 256;

/// Whether a pattern without flags can backtrack super-linearly, by `regexp/no-super-linear-backtracking`; `None`
/// when it does not parse as such a pattern, nests too deep or refers back to more than one group.
pub fn super_linear(source: &str) -> Option<bool> {
    if nesting(source, false) > MAX_NESTING {
        return None;
    }
    let pattern = ast::parse(source, false, false)?;
    if pattern
        .nodes
        .iter()
        .any(|node| node.kind == ast::Kind::Backreference && node.resolved.len() > 1)
    {
        return None;
    }
    Some(checks::backtracking::backtracks(&Analysis::new(
        &pattern,
        Flags::of(""),
    )))
}

/// Whether a `v` pattern has a negated class and a string: regexpp 4.12.2 lets a negated class that starts with a
/// range hold strings, where the engine's parser refuses it, so the plugin reads a pattern the engine cannot.
fn negated_strings(source: &str, flags: Flags) -> bool {
    flags.unicode_sets && !flags.unicode && source.contains("[^") && source.contains("\\q{")
}

/// How deep groups and classes nest, read from the text before the parser recurses through them. Inside a class
/// parentheses are literal; only a `v` pattern nests classes, elsewhere `[` in a class is literal and the first
/// `]` closes it.
pub fn nesting(source: &str, unicode_sets: bool) -> usize {
    let (mut depth, mut deepest, mut escaped, mut classes) = (0usize, 0, false, 0usize);
    for character in source.chars() {
        match character {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '[' if classes == 0 || unicode_sets => {
                classes += 1;
                depth += 1;
                deepest = deepest.max(depth);
            }
            ']' if classes > 0 => {
                classes -= 1;
                depth = depth.saturating_sub(1);
            }
            '(' if classes == 0 => {
                depth += 1;
                deepest = deepest.max(depth);
            }
            ')' if classes == 0 => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    deepest
}

/// Whether a count of more than 2^53 - 1 is written, which regexpp reads and oxc refuses.
pub fn huge_count(source: &str) -> bool {
    source
        .split(|character: char| !character.is_ascii_digit())
        .any(|digits| digits.trim_start_matches('0').len() >= 16)
}

fn refuse(context: &mut Context) {
    context
        .findings
        .retain(|reported| !reported.finding.rule.starts_with("regexp/"));
    let file = context.display().to_string();
    let rules: Vec<&str> = RULES
        .iter()
        .copied()
        .filter(|rule| context.selected.contains(rule))
        .collect();
    let finding = Finding {
        file,
        line: 1,
        column: 1,
        rule: HAND_BACK.into(),
        message: rules.join(","),
        symbol: None,
        priority: None,
        arguments: None,
        end: None,
    };
    context.findings.push(Reported::from(finding));
}

#[cfg(test)]
mod tests {
    #[test]
    fn deep_nesting_and_counts_past_the_parser_are_left_to_eslint() {
        assert_eq!(super::nesting(r"(\((a)[)]\[)", false), 2);
        assert!(super::nesting(&"(".repeat(300), false) > super::MAX_NESTING);
        assert!(super::huge_count("a{9007199254740993}"));
        assert!(!super::huge_count("a{0009007199254740}"));
    }

    #[test]
    fn brackets_inside_a_class_do_not_hide_group_depth() {
        // The case from the ticket: each `)` closes inside a class, so the groups really nest 40,000 deep.
        let hidden = format!("{}[{}]", "(".repeat(200), ")".repeat(200)).repeat(200);
        assert!(super::nesting(&hidden, false) > super::MAX_NESTING);
        assert!(super::nesting(&hidden, true) > super::MAX_NESTING);
        assert_eq!(super::nesting("([)]", false), 2);
        assert_eq!(super::nesting(r"[\]((]", false), 1);
        assert_eq!(super::nesting("[[[a]]]", false), 1);
        assert_eq!(super::nesting("[[[a]]]", true), 3);
        assert_eq!(super::nesting("a]]](b)", false), 1);
    }
}
