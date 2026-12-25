//! `react-no-literal-id-in-list-component`: a literal DOM id in a component rendered once per item.
use super::list_renders::{export_name_of, is_rendered_per_item, literal_text};
use crate::typescript::rules::Context;
use crate::typescript::rules::react::name_of;
use crate::typescript::rules::react::names::enclosing_component;
use crate::typescript::rules::support::view::Node;
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

const RULE: &str = "react-no-literal-id-in-list-component";
const ELSEWHERE: &str = "rendered-per-item-elsewhere";
const REFERENCE_ATTRIBUTES: [&str; 7] = [
    "htmlFor",
    "aria-labelledby",
    "aria-describedby",
    "aria-controls",
    "aria-owns",
    "list",
    "form",
];
const LOOKUP_METHODS: [&str; 2] = ["getElementById", "querySelector"];

static SPACES: LazyLock<Regex> = LazyLock::new(|| {
    let spaces = r"[\t\n\x0B\x0C\r    -     　﻿]+";
    Regex::new(spaces).expect("pattern")
});

struct Candidate<'s> {
    attribute: Node<'s>,
    value: String,
    function: u32,
    name: String,
}

fn message(id: &str) -> String {
    format!(
        "This component is rendered once per item, so the literal id `{id}` repeats on the page and its label or \
         `aria-*` reference points at the first copy. Use `useId()` (`const id = useId();`), an id built from the \
         item (`${{prefix}}-${{item.id}}`), or an id passed in by the parent."
    )
}

fn add_ids(references: &mut HashMap<u32, HashSet<String>>, owner: u32, text: &str) {
    let known = references.entry(owner).or_default();
    for id in SPACES.split(text) {
        known.insert(id.strip_prefix('#').unwrap_or(id).to_string());
    }
}

fn called_method(call: Node) -> Option<String> {
    let callee = call
        .node("callee")
        .filter(|callee| callee.is("MemberExpression") && !callee.flag("computed"))?;
    name_of(callee.node("property"))
}

pub fn check(context: &mut Context) {
    let Some((view, _)) = context.estree else { return };
    let mut candidates: Vec<Candidate> = Vec::new();
    let mut references: HashMap<u32, HashSet<String>> = HashMap::new();
    let mut listed: HashSet<String> = HashSet::new();
    for node in view.nodes() {
        match node.kind() {
            "JSXAttribute" => {
                let key = node
                    .node("name")
                    .filter(|name| name.is("JSXIdentifier"))
                    .and_then(|name| name_of(Some(name)));
                let Some(text) = literal_text(node.node("value")) else {
                    continue;
                };
                let owner = enclosing_component(node);
                match (key.as_deref(), owner) {
                    (Some("id"), Some((function, name))) if !text.is_empty() => {
                        candidates.push(Candidate {
                            attribute: node,
                            value: text,
                            function: function.start(),
                            name,
                        });
                    }
                    (Some(key), Some((function, _))) if REFERENCE_ATTRIBUTES.contains(&key) => {
                        add_ids(&mut references, function.start(), &text);
                    }
                    _ => {}
                }
            }
            "CallExpression" => {
                let looked = called_method(node).is_some_and(|method| LOOKUP_METHODS.contains(&method.as_str()));
                let text = literal_text(node.list("arguments").first().copied().flatten());
                if let (true, Some(text), Some((function, _))) = (looked, text, enclosing_component(node)) {
                    add_ids(&mut references, function.start(), &text);
                }
            }
            "JSXOpeningElement" => {
                let name = node
                    .node("name")
                    .filter(|name| name.is("JSXIdentifier"))
                    .and_then(|name| name_of(Some(name)));
                if let Some(name) = name.filter(|name| name.starts_with(|first: char| first.is_ascii_uppercase())) {
                    if is_rendered_per_item(node) {
                        listed.insert(name);
                    }
                }
            }
            _ => {}
        }
    }
    let program = view.program();
    for Candidate {
        attribute,
        value,
        function,
        name,
    } in candidates
    {
        if !references.get(&function).is_some_and(|ids| ids.contains(&value)) {
            continue;
        }
        let (start, end) = (attribute.start(), Some(attribute.end()));
        if listed.contains(&name) {
            context.report_range(RULE, start, end, message(&value));
        } else if let Some(export) = export_name_of(program, &name) {
            context.report_when(RULE, start, end, message(&value), vec![(ELSEWHERE.into(), export)]);
        }
    }
}
