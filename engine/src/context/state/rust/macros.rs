use super::expressions::{MUTATING, READ_ONLY_MACROS};
use super::{Lower, base};
use crate::context::state::facts::Open;
use crate::engine::source::ancestor;
use tree_sitter::Node;

const COMPOUND: &[&str] = &["+=", "-=", "*=", "/=", "%=", "^=", "|=", "&=", "<<=", ">>="];

fn word(letter: char) -> bool {
    letter.is_alphanumeric() || letter == '_'
}

fn places<'t>(tokens: &'t str, needle: &'t str) -> impl Iterator<Item = (usize, &'t str)> {
    tokens
        .match_indices(needle)
        .map(|(at, _)| (at, &tokens[at + needle.len()..]))
}

fn packed(text: &str) -> String {
    let mut found = String::new();
    for part in text.split_whitespace() {
        if found.ends_with(word) && part.starts_with(word) {
            found.push(' ');
        }
        found.push_str(part);
    }
    found
}

fn mutated(rest: &str) -> bool {
    let method = rest.strip_prefix('.').and_then(|it| it.split_once('('));
    method.is_some_and(|(name, _)| MUTATING.contains(&name))
}

fn changed(tokens: &str, field: &str, reading: bool) -> bool {
    let needle = format!(".{field}");
    places(tokens, &needle).any(|(at, rest)| {
        if rest.starts_with(word) || rest.starts_with('(') {
            return false;
        }
        let assigned = rest.starts_with('=') && !rest.starts_with("==") && !rest.starts_with("=>");
        let compound = COMPOUND.iter().any(|it| rest.starts_with(it));
        let before = tokens[..at].trim_end_matches(|c: char| word(c) || c == '.');
        let written = before.ends_with("write!(") || before.ends_with("writeln!(");
        !reading || assigned || compound || written || mutated(rest) || before.ends_with("&mut ")
    })
}

fn built(tokens: &str, owner: &str) -> bool {
    let needle = format!("{owner}{{");
    tokens
        .match_indices(&needle)
        .any(|(at, _)| !tokens[..at].ends_with(word))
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
        let reading = READ_ONLY_MACROS.contains(&name);
        let tokens = packed(self.text(node));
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
        let Some(name) = node.child_by_field_name("name") else {
            return;
        };
        let written = base(self.text(name));
        let own = written == self.owner || (written == "Self" && self.own_impl(node));
        let listed = self.accounted.contains(&node.id());
        if own && !listed && !super::owners::tested(self.file, node) {
            self.everything();
        }
    }
}

pub fn sweep(lower: &mut Lower, places: &[Node]) {
    for &node in places {
        match node.kind() {
            "struct_expression" => lower.unlisted(node),
            "macro_invocation" | "macro_definition" if !super::owners::tested(lower.file, node) => lower.tokens(node),
            _ => {}
        }
    }
}
