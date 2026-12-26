//! The twelve rules that read message descriptors. Each walks the file's sites in ESLint's order and the messages of
//! each site as the plugin's `checkNode` does: what it does with a message, and whether a message `parse` rejects
//! ends the site (`return`) or moves to the next message (`continue`), follow the rule's source. A `parseError` row
//! only survives for `no-invalid-icu`, as the preset drops it for the others.
use super::Run;
use super::icu::{Element, Format};
use super::messages::{Message, Origin, Site};
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::strings::is_space;
use crate::typescript::unicode::Property;
use serde_json::Value as Json;
use std::borrow::Cow;
use std::sync::LazyLock;

const INVALID_ICU: &str = "formatjs/no-invalid-icu";
const PLACEHOLDERS: &str = "formatjs/enforce-placeholders";
const PLURAL_ONE: &str = "formatjs/no-missing-icu-plural-one-placeholders";
const IGNORE_TAG: &str = "ignoreTag";
const OBJECT: &str = "ObjectExpression";
const PROPERTY: &str = "Property";
const COMPLEXITY_LIMIT: f64 = 20.0;

/// What a rule does after a message `parse` rejects: the next message, or the next site.
#[derive(PartialEq)]
enum Next {
    Message,
    Site,
}

pub fn check(run: &mut Run, rule: &'static str, options: &[Json], sites: &[Site]) {
    for site in sites.iter().filter(|site| reads(rule, site.origin)) {
        let messages = match &site.messages {
            Ok(messages) => messages,
            Err(thrown) if rule == INVALID_ICU => {
                report_invalid(run, site.node, thrown);
                continue;
            }
            Err(_) => return run.refuse(rule),
        };
        match rule.trim_start_matches("formatjs/") {
            "enforce-default-message" => messages
                .iter()
                .for_each(|message| default_message(run, rule, options, message)),
            "enforce-description" => messages
                .iter()
                .for_each(|message| description(run, rule, options, message)),
            "enforce-placeholders" => placeholders(run, site, options, messages),
            _ => trees(run, rule, options, site, messages),
        }
    }
}

/// `enforce-placeholders` leaves declarations out, and `no-missing-icu-plural-one-placeholders` reads no settings.
fn reads(rule: &str, origin: Origin) -> bool {
    match rule {
        PLACEHOLDERS => origin != Origin::Declaration,
        PLURAL_ONE => origin != Origin::Use { additional: true },
        _ => true,
    }
}

fn mode(options: &[Json]) -> Option<&str> {
    options.first().and_then(Json::as_str)
}

fn default_message(run: &mut Run, rule: &'static str, options: &[Json], message: &Message) {
    let part = Part {
        text: message.text.as_deref(),
        node: message.node,
        not_literal: "`defaultMessage` has to be a non-empty string literal, or a template literal without variables",
        missing: "`defaultMessage` has to be specified in message descriptor",
    };
    required(run, rule, options, message, &part);
}

fn description(run: &mut Run, rule: &'static str, options: &[Json], message: &Message) {
    let part = Part {
        text: message.description.as_deref(),
        node: message.description_node,
        not_literal: "`description` has to be a non-empty string literal",
        missing: "`description` has to be specified in message descriptor",
    };
    required(run, rule, options, message, &part);
}

/// A part a message has to have, and what to report when it is no literal or is missing.
struct Part<'a, 'v> {
    text: Option<&'a str>,
    node: Option<Node<'v>>,
    not_literal: &'static str,
    missing: &'static str,
}

/// Reports a part of a message that is written but not as a literal, or missing.
fn required(run: &mut Run, rule: &'static str, options: &[Json], message: &Message, part: &Part) {
    if part.text.is_some_and(|text| !text.is_empty()) {
        return;
    }
    match part.node {
        Some(node) if mode(options) == Some("literal") => run.report(rule, node, part.not_literal),
        Some(_) => {}
        None => run.report(rule, message.descriptor, part.missing),
    }
}

/// `no-invalid-icu`'s report, which the preset drops on a call that passes `{ ignoreTag: true }`.
fn report_invalid(run: &mut Run, node: Node, error: &str) {
    if !ignores_tags(node) {
        run.report(INVALID_ICU, node, &format!("Failed to parse message string {error}"));
    }
}

/// `dropTagIgnoringCalls`: the nearest call or opening element at or above the node is a call whose third argument
/// is an object whose first plain `ignoreTag` property is the literal `true`.
fn ignores_tags(node: Node) -> bool {
    let Some(call) = std::iter::once(node)
        .chain(node.ancestors())
        .find(|node| node.is("CallExpression") || node.is("JSXOpeningElement"))
    else {
        return false;
    };
    let Some(options) = call
        .list("arguments")
        .get(2)
        .copied()
        .flatten()
        .filter(|options| options.is(OBJECT))
    else {
        return false;
    };
    let named = options.nodes("properties").into_iter().find(|property| {
        property.is(PROPERTY)
            && !property.flag("computed")
            && property.node("key").is_some_and(|key| key_is(key, IGNORE_TAG))
    });
    named
        .and_then(|property| property.node("value"))
        .is_some_and(|value| value.is("Literal") && value.get("value") == Value::Bool(true))
}

/// `keyName` of the filter: a key's `name`, else its `value`, compared with a string.
fn key_is(key: Node, name: &str) -> bool {
    key.text("name")
        .or_else(|| key.text("value"))
        .is_some_and(|text| text == name)
}

/// The ICU rules other than `enforce-placeholders`, which all parse the message as the plugin does by default.
fn trees(run: &mut Run, rule: &'static str, options: &[Json], site: &Site, messages: &[Message]) {
    for message in messages {
        let Some((text, node)) = message.icu() else { continue };
        let tree = run.tree(text, false);
        let elements = match tree.as_ref() {
            Ok(elements) => elements,
            Err(error) if rule == INVALID_ICU => {
                report_invalid(run, node, error);
                continue;
            }
            Err(_) if after_rejection(rule) == Next::Site => return,
            Err(_) => continue,
        };
        match rule.trim_start_matches("formatjs/") {
            "no-complex-selectors" => complex(run, rule, options, node, elements),
            "no-multiple-plurals" if plurals(elements) > 1 => {
                run.report(rule, site.node, "Multiple plural rules in the same message");
            }
            "no-offset" if has_offset(elements) => run.report(rule, node, "offset is not allowed"),
            "no-useless-message" => useless(run, rule, node, elements),
            "no-missing-icu-plural-one-placeholders" if counts_with_one(elements, true) => run.report(
                rule,
                node,
                "Use `one {# item}` instead of `one {1 item}` in ICU messages.",
            ),
            "no-multiple-whitespaces" if !spaced_singly(elements) => {
                run.report(rule, node, "Multiple consecutive whitespaces are not allowed");
            }
            "prefer-full-sentence" => full_sentence(run, rule, node, elements),
            "prefer-pound-in-plural" if repeats_count(elements) => run.report(
                rule,
                node,
                "Prefer using # to reference the count in the plural argument instead of repeating the argument.",
            ),
            _ => {}
        }
    }
}

fn after_rejection(rule: &str) -> Next {
    match rule.trim_start_matches("formatjs/") {
        "no-complex-selectors" | "no-multiple-whitespaces" | "prefer-full-sentence" | "prefer-pound-in-plural" => {
            Next::Site
        }
        _ => Next::Message,
    }
}

/// `String(number)` for the counts a message prints: whole numbers as digits.
pub fn js_number(number: f64) -> String {
    if number.fract() == 0.0 && number.abs() < 1e21 {
        format!("{}", number as i128)
    } else {
        number.to_string()
    }
}

fn complex(run: &mut Run, rule: &'static str, options: &[Json], node: Node, elements: &[Element]) {
    let limit = options
        .first()
        .and_then(|option| option.get("limit"))
        .and_then(Json::as_f64)
        .unwrap_or(COMPLEXITY_LIMIT);
    let complexity = complexity(elements);
    if complexity > limit {
        let message = format!(
            "Message complexity is too high ({} vs limit at {})",
            js_number(complexity),
            js_number(limit)
        );
        run.report(rule, node, &message);
    }
}

/// `calculateComplexity`: a select or plural multiplies the sum of its options by what follows it, a tag its children.
fn complexity(elements: &[Element]) -> f64 {
    let Some((first, rest)) = elements.split_first() else {
        return 1.0;
    };
    let own = match first {
        Element::Select { .. } | Element::Plural { .. } => {
            first.choices().iter().map(|(_, value)| complexity(value)).sum::<f64>()
        }
        Element::Tag { children, .. } => complexity(children),
        _ => 1.0,
    };
    own * complexity(rest)
}

/// The plurals of the message and of the options of its plurals, not those under a select or tag.
fn plurals(elements: &[Element]) -> usize {
    elements
        .iter()
        .filter(|element| matches!(element, Element::Plural { .. }))
        .map(|plural| 1 + plural.choices().iter().map(|(_, value)| plurals(value)).sum::<usize>())
        .sum()
}

fn has_offset(elements: &[Element]) -> bool {
    elements.iter().any(|element| match element {
        Element::Plural { offset, .. } if *offset != 0.0 && !offset.is_nan() => true,
        Element::Plural { .. } => element.choices().iter().any(|(_, value)| has_offset(value)),
        _ => false,
    })
}

fn useless(run: &mut Run, rule: &'static str, node: Node, elements: &[Element]) {
    let message = match elements {
        [Element::Argument(_)] => "Unnecessary formatted message.",
        [
            Element::Formatted {
                kind: Format::Number, ..
            },
        ] => "Unnecessary formatted message: just use FormattedNumber or intl.formatNumber.",
        [Element::Formatted { kind: Format::Date, .. }] => {
            "Unnecessary formatted message: just use FormattedDate or intl.formatDate."
        }
        [Element::Formatted { kind: Format::Time, .. }] => {
            "Unnecessary formatted message: just use FormattedTime or intl.formatTime."
        }
        _ => return,
    };
    run.report(rule, node, message);
}

/// `/\b1\b/` of JavaScript: a `1` with no ASCII word character on either side.
pub fn has_lone_one(text: &str) -> bool {
    let word = |byte: Option<&u8>| byte.is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_');
    let bytes = text.as_bytes();
    (0..bytes.len()).any(|at| {
        bytes[at] == b'1' && !word(at.checked_sub(1).and_then(|before| bytes.get(before))) && !word(bytes.get(at + 1))
    })
}

/// `no-missing-icu-plural-one-placeholders`: a literal under a plural's `one` option, through selects and tags, that
/// writes the count as `1`.
fn counts_with_one(elements: &[Element], root: bool) -> bool {
    elements.iter().any(|element| match element {
        Element::Plural { options, .. } if options.iter().any(|(key, _)| key == "one") => options
            .iter()
            .find(|(key, _)| key == "one")
            .is_some_and(|(_, value)| counts_with_one(value, false)),
        Element::Select { .. } => element.choices().iter().any(|(_, value)| counts_with_one(value, root)),
        Element::Tag { children, .. } => counts_with_one(children, root),
        Element::Literal(text) => !root && has_lone_one(text),
        _ => false,
    })
}

/// `isAstValid` of `no-multiple-whitespaces`; a tag answers for the rest of its list, as the plugin's early return does.
fn spaced_singly(elements: &[Element]) -> bool {
    for element in elements {
        match element {
            Element::Literal(text) if doubled_space(text) => return false,
            Element::Select { .. } | Element::Plural { .. }
                if !element.choices().iter().all(|(_, value)| spaced_singly(value)) =>
            {
                return false;
            }
            Element::Tag { children, .. } => return spaced_singly(children),
            _ => {}
        }
    }
    true
}

pub fn doubled_space(text: &str) -> bool {
    let mut previous = false;
    text.chars().any(|character| {
        let space = is_space(character);
        let doubled = previous && space;
        previous = space;
        doubled
    })
}

/// The leading, trailing and adjacency issues of `prefer-full-sentence`, after the preset's spaceless-script filter;
/// the preset reports the first one left.
fn full_sentence(run: &mut Run, rule: &'static str, node: Node, elements: &[Element]) {
    let mut issues = Vec::new();
    sentence_issues(elements, &mut issues);
    let spaceless = spaceless_script(&text_of(run, node));
    let Some(issue) = issues
        .into_iter()
        .find(|issue| !(spaceless && *issue == Issue::Adjacent))
    else {
        return;
    };
    let message = match issue {
        Issue::Leading => "Messages should be full sentences — leading whitespace suggests string concatenation",
        Issue::Trailing => "Messages should be full sentences — trailing whitespace suggests string concatenation",
        Issue::Adjacent => {
            "Placeholders should not be joined directly to words or units — use ICU syntax or an Intl formatter"
        }
    };
    run.report(rule, node, message);
}

#[derive(Clone, Copy, PartialEq)]
enum Issue {
    Leading,
    Trailing,
    Adjacent,
}

fn first_boundary(elements: &[Element]) -> Option<&Element> {
    match elements.first()? {
        Element::Tag { children, .. } => first_boundary(children),
        first => Some(first),
    }
}

fn last_boundary(elements: &[Element]) -> Option<&Element> {
    match elements.last()? {
        Element::Tag { children, .. } => last_boundary(children),
        last => Some(last),
    }
}

fn is_placeholder(element: &Element) -> bool {
    !matches!(element, Element::Literal(_) | Element::Tag { .. })
}

/// `\p{L}` of a JavaScript regular expression.
pub fn is_letter(character: char) -> bool {
    static LETTER: LazyLock<Option<Property>> = LazyLock::new(|| Property::named("L"));
    LETTER.as_ref().is_some_and(|letters| letters.contains(character))
}

/// `findMessageIssues`, in the order the plugin pushes them.
fn sentence_issues(elements: &[Element], issues: &mut Vec<Issue>) {
    let (first, last) = (first_boundary(elements), last_boundary(elements));
    if let (Some(only @ Element::Literal(text)), Some(other), [_]) = (first, last, elements)
        && std::ptr::eq(only, other)
        && text.chars().all(is_space)
    {
        return;
    }
    if let Some(Element::Literal(text)) = first
        && text.starts_with(is_space)
    {
        issues.push(Issue::Leading);
    }
    if let Some(Element::Literal(text)) = last
        && text.ends_with(is_space)
    {
        issues.push(Issue::Trailing);
    }
    for pair in elements.windows(2) {
        let adjacent = match (&pair[0], &pair[1]) {
            (Element::Literal(text), next) => text.chars().last().is_some_and(is_letter) && is_placeholder(next),
            (current, Element::Literal(text)) => is_placeholder(current) && text.chars().next().is_some_and(is_letter),
            _ => false,
        };
        if adjacent {
            issues.push(Issue::Adjacent);
        }
    }
    for element in elements {
        match element {
            Element::Select { .. } | Element::Plural { .. } => element
                .choices()
                .iter()
                .for_each(|(_, value)| sentence_issues(value, issues)),
            Element::Tag { children, .. } => sentence_issues(children, issues),
            _ => {}
        }
    }
}

/// `textOf` of the preset's filters: an attribute's value, a template's cooked text, a string value, else the source.
pub fn text_of(run: &Run, node: Node) -> String {
    let target = if node.is("JSXAttribute") {
        node.node("value")
    } else {
        Some(node)
    };
    let Some(target) = target else { return String::new() };
    if target.is("TemplateLiteral") {
        let cooked = target
            .nodes("quasis")
            .into_iter()
            .map(|quasi| match quasi.get("value") {
                Value::Node(at) => quasi.view.at(at).text("cooked").map_or_default(Cow::into_owned),
                _ => String::new(),
            });
        return cooked.collect();
    }
    match target.get("value") {
        value @ Value::Text(..) => target.view.text(value).map_or_default(Cow::into_owned),
        _ => run.source(target).to_string(),
    }
}

/// `dropSpacelessScriptMessages`: a script written without spaces between words, where adjacency is no issue.
fn spaceless_script(text: &str) -> bool {
    static SCRIPTS: LazyLock<Vec<Property>> = LazyLock::new(|| {
        let names = [
            "Han", "Hiragana", "Katakana", "Hangul", "Thai", "Lao", "Khmer", "Myanmar",
        ];
        names
            .iter()
            .filter_map(|script| Property::named(&format!("Script={script}")))
            .collect()
    });
    text.chars()
        .any(|character| SCRIPTS.iter().any(|script| script.contains(character)))
}

fn is_count(element: &Element, name: &str) -> bool {
    match element {
        Element::Argument(argument) => argument == name,
        Element::Formatted {
            kind: Format::Number,
            name: argument,
            styled: false,
        } => argument == name,
        _ => false,
    }
}

/// `prefer-pound-in-plural`: an argument or plain number right before, or a space before, a plural of the same name,
/// or one inside a plural's options (through tags and selects) that names the plural's argument.
fn repeats_count(elements: &[Element]) -> bool {
    elements.iter().enumerate().any(|(at, element)| match element {
        Element::Argument(name)
        | Element::Formatted {
            kind: Format::Number,
            name,
            styled: false,
        } => {
            let plural_named = |element: Option<&Element>| {
                matches!(
                    element,
                    Some(Element::Plural { name: plural, .. }) if plural == name
                )
            };
            let spaced = matches!(
                elements.get(at + 1),
                Some(Element::Literal(space)) if space == " "
            ) && plural_named(elements.get(at + 2));
            spaced || plural_named(elements.get(at + 1))
        }
        Element::Plural { name, .. } => element.choices().iter().any(|(_, value)| names_count(value, name)),
        Element::Select { .. } => element.choices().iter().any(|(_, value)| repeats_count(value)),
        Element::Tag { children, .. } => repeats_count(children),
        _ => false,
    })
}

fn names_count(elements: &[Element], name: &str) -> bool {
    elements.iter().any(|element| match element {
        Element::Tag { children, .. } => names_count(children, name),
        Element::Select { .. } => element.choices().iter().any(|(_, value)| names_count(value, name)),
        _ => is_count(element, name),
    })
}

/// `checkPlaceholders`: the placeholders a message names against the keys of the values passed with it.
fn placeholders(run: &mut Run, site: &Site, options: &[Json], messages: &[Message]) {
    let Some(ignore_tag) = message_ignore_tag(site.node) else {
        return;
    };
    let listed = options
        .first()
        .and_then(|option| option.get("ignoreList"))
        .and_then(Json::as_array);
    let ignored: Vec<&str> = listed.map_or_else(Vec::new, |list| list.iter().filter_map(Json::as_str).collect());
    for message in messages {
        let Some((text, node)) = message.icu() else { continue };
        let values = match message.values {
            Some(values) if !values.is(OBJECT) => continue,
            Some(values)
                if values
                    .nodes("properties")
                    .iter()
                    .any(|property| property.is("SpreadElement")) =>
            {
                continue;
            }
            values => values,
        };
        let Some(keys) = values.map_or(Some(Vec::new()), value_keys) else {
            return run.refuse(PLACEHOLDERS);
        };
        let tree = run.tree(text, ignore_tag);
        let Ok(elements) = tree.as_ref() else { continue };
        let mut names = Vec::new();
        argument_names(elements, &mut names);
        let missing: Vec<&str> = names
            .iter()
            .map(String::as_str)
            .filter(|name| !ignored.contains(name) && !keys.iter().any(|(key, _)| key == name))
            .collect();
        if !missing.is_empty() && !dynamic_jsx_values(node) {
            run.report(
                PLACEHOLDERS,
                node,
                &format!(
                    "Missing value(s) for the following placeholder(s): {}.",
                    missing.join(", ")
                ),
            );
        }
        for (key, property) in keys {
            if !ignored.contains(&key.as_str()) && !names.contains(&key) {
                run.report(PLACEHOLDERS, property, "Value not used by the message.");
            }
        }
    }
}

/// `messageIgnoreTag`: a call's third argument decides `ignoreTag`; `None` when it is a value the plugin gives up on.
fn message_ignore_tag(node: Node) -> Option<bool> {
    let Some(options) = node
        .is("CallExpression")
        .then(|| node.list("arguments").get(2).copied().flatten())
        .flatten()
    else {
        return Some(false);
    };
    if !options.is(OBJECT) {
        return None;
    }
    let mut ignore_tag = false;
    for property in options.nodes("properties") {
        let plain = property.is(PROPERTY)
            && !property.flag("computed")
            && !property.flag("method")
            && property.text("kind").as_deref() == Some("init");
        if !plain {
            return None;
        }
        let key = property.node("key")?;
        let named = if key.is("Identifier") {
            key.text("name").is_some_and(|name| name == IGNORE_TAG)
        } else {
            key.is("Literal") && key_is(key, IGNORE_TAG)
        };
        if !named {
            continue;
        }
        match property
            .node("value")
            .filter(|value| value.is("Literal"))
            .map(|value| value.get("value"))
        {
            Some(Value::Bool(value)) => ignore_tag = value,
            _ => return None,
        }
    }
    Some(ignore_tag)
}

/// The value keys in `Map` order: first insertion keeps its place, the latest property wins. `None` for a key whose
/// `String(value)` the port does not compute.
fn value_keys(values: Node) -> Option<Vec<(String, Node)>> {
    let mut keys: Vec<(String, Node)> = Vec::new();
    for property in values
        .nodes("properties")
        .into_iter()
        .filter(|property| property.is(PROPERTY) && !property.flag("computed"))
    {
        let key = property.node("key")?;
        let name = match (key.kind(), key.get("value")) {
            ("Identifier", _) => key.text("name")?.into_owned(),
            (_, Value::Number(number)) if number.fract() == 0.0 && number.abs() < 1e21 => js_number(number),
            (_, value @ Value::Text(..)) => key.view.text(value)?.into_owned(),
            _ => return None,
        };
        match keys.iter_mut().find(|(known, _)| *known == name) {
            Some(entry) => entry.1 = property,
            None => keys.push((name, property)),
        }
    }
    Some(keys)
}

/// `collectMessageArguments` keys: every element with a name, tags' children, then select and plural options.
fn argument_names(elements: &[Element], names: &mut Vec<String>) {
    for element in elements {
        let Some(name) = element.name() else { continue };
        if !names.iter().any(|known| known == name) {
            names.push(name.to_string());
        }
        if let Element::Tag { children, .. } = element {
            argument_names(children, names);
        }
        element
            .choices()
            .iter()
            .for_each(|(_, value)| argument_names(value, names));
    }
}

/// `dropStaticJsxValues`: the nearest opening element at or above the node passes `values` as an expression that is
/// not an object literal.
fn dynamic_jsx_values(node: Node) -> bool {
    let Some(element) = std::iter::once(node)
        .chain(node.ancestors())
        .find(|node| node.is("JSXOpeningElement"))
    else {
        return false;
    };
    let values = element.nodes("attributes").into_iter().find(|attribute| {
        attribute.is("JSXAttribute")
            && attribute
                .node("name")
                .is_some_and(|name| name.is("JSXIdentifier") && name.text("name").is_some_and(|name| name == "values"))
    });
    let expression = values
        .and_then(|values| values.node("value"))
        .filter(|value| value.is("JSXExpressionContainer"))
        .and_then(|value| value.node("expression"));
    expression.is_some_and(|expression| !expression.is(OBJECT))
}
