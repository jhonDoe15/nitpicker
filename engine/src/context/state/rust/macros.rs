use super::{Lower, base, children};
use crate::context::state::facts::Open;
use crate::engine::source::{ancestor, walk};
use tree_sitter::Node;

const READ_ONLY: &[&str] = &[
    "write",
    "writeln",
    "format",
    "format_args",
    "print",
    "println",
    "eprint",
    "eprintln",
    "assert",
    "assert_eq",
    "assert_ne",
    "debug_assert",
    "debug_assert_eq",
    "debug_assert_ne",
    "panic",
    "matches",
    "trace",
    "debug",
    "info",
    "warn",
    "error",
    "log",
];

fn word(letter: char) -> bool {
    letter.is_alphanumeric() || letter == '_'
}

fn places<'t>(tokens: &'t str, needle: &'t str) -> impl Iterator<Item = (usize, &'t str)> {
    tokens.match_indices(needle).map(|(at, _)| (at, &tokens[at + needle.len()..]))
}

fn changed(tokens: &str, field: &str, reading: bool) -> bool {
    let needle = format!(".{field}");
    places(tokens, &needle).any(|(at, rest)| {
        if rest.starts_with(word) || rest.starts_with('(') {
            return false;
        }
        let assigned = rest.starts_with('=') && !rest.starts_with("==") && !rest.starts_with("=>");
        let compound = ["+=", "-=", "*=", "/=", "|=", "&="].iter().any(|it| rest.starts_with(it));
        let before = tokens[..at].trim_end_matches(|c: char| word(c) || c == '.');
        !reading || assigned || compound || before.ends_with("&mut")
    })
}

fn built(tokens: &str, owner: &str) -> bool {
    let needle = format!("{owner}{{");
    tokens.match_indices(&needle).any(|(at, _)| !tokens[..at].ends_with(word))
}

impl Lower<'_> {
    fn everything(&mut self) {
        for field in self.fields.clone() {
            self.opened.entry(field).or_insert(Open::Unrecognised);
        }
    }

    fn own_impl(&self, node: Node) -> bool {
        let holder = ancestor(node, &["impl_item"]).and_then(|it| it.child_by_field_name("type"));
        holder.is_some_and(|it| base(self.text(it)) == self.owner)
    }

    fn tokens(&mut self, node: Node) {
        let named = node.child_by_field_name("macro").map_or("", |it| self.text(it));
        let name = named.rsplit("::").next().unwrap_or(named);
        let reading = READ_ONLY.contains(&name);
        let spaced: Vec<&str> = self.text(node).split_whitespace().collect();
        let joined = spaced.join(" ").replace("&mut ", "&mut\u{1}");
        let tokens: String = joined.replace(' ', "").replace('\u{1}', "");
        let own = built(&tokens, &self.owner) || (self.own_impl(node) && built(&tokens, "Self"));
        if own && name != "matches" {
            self.everything();
        }
        for field in self.fields.clone() {
            if changed(&tokens, &field, reading) {
                self.opened.entry(field).or_insert(Open::Unrecognised);
            }
        }
    }

    fn unlisted(&mut self, node: Node) {
        let Some(name) = node.child_by_field_name("name") else { return };
        let written = base(self.text(name));
        let own = written == self.owner || (written == "Self" && self.own_impl(node));
        let listed = children(node).is_empty() || self.accounted.contains(&node.id());
        if own && !listed && !super::owners::tested(self.file, node) {
            self.everything();
        }
    }
}

pub fn sweep(lower: &mut Lower) {
    let mut found = Vec::new();
    walk(lower.file.tree.root_node(), |node| {
        if matches!(node.kind(), "macro_invocation" | "macro_definition" | "struct_expression") {
            found.push(node);
        }
    });
    for node in found {
        match node.kind() {
            "struct_expression" => lower.unlisted(node),
            _ if super::owners::tested(lower.file, node) => {}
            _ => lower.tokens(node),
        }
    }
}
