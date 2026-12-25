//! `no-time-only-unique-name`: a temp directory, file name or record id made unique only by the current time.
//! Ported from `no-time-only-unique-name.mts`.
use super::time_values::{has_clock, is_join, is_time_only_text, mentions_tmpdir};
use crate::typescript::rules::Context;
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::runtime::walk::name_of;
use crate::typescript::rules::support::view::Node;
use crate::typescript::strings::is_space;
use std::collections::HashSet;

const RULE: &str = "no-time-only-unique-name";
const WRITERS: [&str; 9] = [
    "mkdir",
    "mkdirSync",
    "writeFile",
    "writeFileSync",
    "appendFile",
    "appendFileSync",
    "createWriteStream",
    "outputFile",
    "ensureDir",
];
const ID_NAMES: [&str; 5] = ["id", "_id", "uid", "key", "name"];
const LABEL_NAMES: [&str; 2] = ["key", "name"];
const DIRECTORY: &str = "This temp path is unique only by the current time, so two calls in the same millisecond share one directory. Create it with `fs.mkdtemp(path.join(os.tmpdir(), \"prefix-\"))`.";
const FILE: &str = "This file name is unique only by the current time, so two writes in the same millisecond share one file. Add a random part (`crypto.randomUUID()`) or use `mkdtemp`.";
const ID: &str = "This id is unique only by the current time, so two records made in the same millisecond share it. Use `crypto.randomUUID()` or add a unique part.";

fn call_name(node: Node) -> String {
    let callee = node.node("callee");
    let name = match callee {
        Some(callee) if callee.is("MemberExpression") => name_of(callee.node("property")),
        other => name_of(other),
    };
    name.unwrap_or_default()
}

fn key_name(node: Node) -> Option<String> {
    if node.is("MemberExpression") && !node.flag("computed") {
        return name_of(node.node("property"));
    }
    if node.is("Identifier") {
        name_of(Some(node))
    } else {
        None
    }
}

fn holder_name(node: Node) -> Option<String> {
    let parent = node.parent()?;
    match parent.kind() {
        "Property" if parent.node("value") == Some(node) && !parent.flag("computed") => name_of(parent.node("key")),
        "AssignmentExpression" if parent.node("right") == Some(node) => key_name(parent.node("left")?),
        "VariableDeclarator" if parent.node("init") == Some(node) => key_name(parent.node("id")?),
        _ => None,
    }
}

fn skip_spaces(text: &str) -> &str {
    text.trim_start_matches(is_space)
}

/// `/slice\(0,\s*10\)|substring\(0,\s*10\)|toDateString|toLocaleDateString|split\(.T.\)\[0\]/u`
fn is_date_only(text: &str) -> bool {
    let cut = |name: &str| {
        text.match_indices(name)
            .any(|(at, _)| skip_spaces(&text[at + name.len()..]).starts_with("10)"))
    };
    let split = text.match_indices("split(").any(|(at, _)| {
        let mut rest = text[at + 6..].chars();
        let any = |character: Option<char>| {
            character.is_some_and(|character| !matches!(character, '\n' | '\r' | '\u{2028}' | '\u{2029}'))
        };
        any(rest.next()) && rest.next() == Some('T') && any(rest.next()) && rest.as_str().starts_with(")[0]")
    });
    cut("slice(0,")
        || cut("substring(0,")
        || text.contains("toDateString")
        || text.contains("toLocaleDateString")
        || split
}

struct Check<'s, 'a, 'v> {
    env: Env<'s, 'a, 'v>,
    reported: HashSet<u32>,
    found: Vec<(u32, u32, &'static str)>,
}

impl<'v> Check<'_, '_, 'v> {
    fn report(&mut self, node: Node<'v>, message: &'static str) {
        if self.reported.insert(node.index) {
            self.found.push((node.start(), node.end(), message));
        }
    }

    fn is_time_id(&self, node: Node<'v>) -> bool {
        let Some(name) = holder_name(node).filter(|name| ID_NAMES.contains(&name.as_str())) else {
            return false;
        };
        if !is_time_only_text(self.env, node) {
            return false;
        }
        !(LABEL_NAMES.contains(&name.as_str()) && is_date_only(self.env.text(node)))
    }

    fn time_only_file_path(&self, call: Node<'v>) -> Option<Node<'v>> {
        let first = call.list("arguments").first().copied().flatten()?;
        if !WRITERS.contains(&call_name(call).as_str()) {
            return None;
        }
        let path = self.env.resolve_constant(Some(first))?;
        (matches!(path.kind(), "TemplateLiteral" | "BinaryExpression" | "CallExpression")
            && is_time_only_text(self.env, path))
        .then_some(path)
    }

    fn call(&mut self, node: Node<'v>) {
        if !is_join(node) && self.is_time_id(node) {
            self.report(node, ID);
        } else if is_join(node) && node.nodes("arguments").into_iter().any(mentions_tmpdir) {
            if is_time_only_text(self.env, node) {
                self.report(node, DIRECTORY);
            }
        } else if let Some(path) = self.time_only_file_path(node) {
            self.report(path, FILE);
        }
    }

    fn text(&mut self, node: Node<'v>, nested_in_join: bool) {
        if mentions_tmpdir(node) && is_time_only_text(self.env, node) && !nested_in_join {
            self.report(node, DIRECTORY);
        } else if self.is_time_id(node) {
            self.report(node, ID);
        }
    }

    fn visit(&mut self, node: Node<'v>) {
        match node.kind() {
            "CallExpression" => self.call(node),
            "TemplateLiteral" => self.text(node, node.parent().is_some_and(is_join)),
            "BinaryExpression" if !node.parent().is_some_and(|parent| parent.is("BinaryExpression")) => {
                self.text(node, false);
            }
            "LogicalExpression" => {
                let fallback = matches!(node.text("operator").as_deref(), Some("||" | "??"));
                let named = node
                    .node("left")
                    .and_then(key_name)
                    .is_some_and(|name| ID_NAMES.contains(&name.as_str()));
                if fallback && named && node.node("right").is_some_and(|right| has_clock(self.env, right)) {
                    self.report(node, ID);
                }
            }
            _ => {}
        }
    }
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let env = Env {
        scopes,
        source: context.file.text,
    };
    let mut check = Check {
        env,
        reported: HashSet::new(),
        found: Vec::new(),
    };
    for node in view.nodes() {
        check.visit(node);
    }
    for (start, end, message) in check.found {
        context.report_range(RULE, start, Some(end), message.to_string());
    }
}
