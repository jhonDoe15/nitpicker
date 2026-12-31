use super::mentions::{self, Mention};
use crate::java::formatter::input::{Input, newlines};
use crate::java::formatter::syntax::{Node, NodeKind, flattened};
use std::collections::HashSet;

/// The names that code uses, and where each declaration that can have Javadoc starts.
fn names_and_starts<'t>(root: &Node<'t>) -> (HashSet<&'t str>, HashSet<usize>) {
    let mut names = HashSet::new();
    let mut starts = HashSet::new();
    let nodes = flattened(root);
    let mut is_import = vec![false; nodes.len()];
    let fields = |members: &[Node], starts: &mut HashSet<usize>| {
        let is_field = |member: &&Node| matches!(member.kind, NodeKind::Variable(_));
        starts.extend(members.iter().filter(is_field).map(|member| member.start));
    };
    for (at, (node, parent)) in nodes.iter().enumerate() {
        is_import[at] = is_import[*parent] || matches!(node.kind, NodeKind::Import(_));
        match &node.kind {
            NodeKind::Identifier(name) | NodeKind::Call { on: None, name, .. } if !is_import[at] => {
                names.insert(*name);
            }
            NodeKind::Package(..) | NodeKind::Method(_) | NodeKind::Module { .. } => {
                starts.insert(node.start);
            }
            NodeKind::New {
                body: Some(members), ..
            } => fields(members, &mut starts),
            NodeKind::Type(declared) => {
                starts.insert(node.start);
                fields(&declared.members, &mut starts);
                for constant in &declared.constants {
                    names.insert(declared.name);
                    starts.insert(constant.start);
                    fields(constant.body.as_deref().unwrap_or_default(), &mut starts);
                }
            }
            _ => {}
        }
    }
    (names, starts)
}

/// The Javadoc comments that belong to a declaration: the last one before its first token. The other comments that
/// may be Javadoc on some runtimes come second.
fn javadoc<'t>(input: &Input<'t>, starts: &HashSet<usize>) -> (Vec<&'t str>, Vec<&'t str>) {
    let (mut found, mut unsure) = (Vec::new(), Vec::new());
    let mut last = None;
    for (at, tok) in input.toks.iter().enumerate() {
        let text = input.of(at);
        if tok.is_token() {
            found.extend(last.take().filter(|_| starts.contains(&tok.start)));
        } else if tok.is_comment() && text.starts_with("/**") && text.len() > 4 {
            last = Some(text);
        } else if text.starts_with("///") {
            unsure.push(text);
        }
    }
    (found, unsure)
}

fn qualified(node: &Node) -> Option<String> {
    match &node.kind {
        NodeKind::Identifier(name) => Some((*name).to_string()),
        NodeKind::Select(on, name) => Some(format!("{}.{name}", qualified(on)?)),
        _ => None,
    }
}

fn is_module_import(input: &Input, import: &Node) -> bool {
    let text = &input.text[import.start..import.end];
    text.split_whitespace().nth(1) == Some("module") && !text.trim_end_matches(';').trim_end().ends_with("module")
}

/// The text without its unused imports.
pub fn removed(input: &Input, root: &Node) -> Option<String> {
    let NodeKind::File { package, imports, .. } = &root.kind else {
        return None;
    };
    if imports.is_empty() {
        return Some(input.text.to_string());
    }
    let own_package = package.as_deref().and_then(|package| match &package.kind {
        NodeKind::Package(_, name) => qualified(name),
        _ => None,
    });
    let (names, mut starts) = names_and_starts(root);
    if package.is_none() {
        starts.insert(imports[0].start);
    }
    let (comments, unsure) = javadoc(input, &starts);
    let is_unused = |import: &Node| {
        let NodeKind::Import(name) = &import.kind else {
            return None;
        };
        let NodeKind::Select(qualifier, name) = &name.kind else {
            return None;
        };
        if is_module_import(input, import) {
            return None;
        }
        let qualifier = qualified(qualifier)?;
        if qualifier == "java.lang" || Some(qualifier) == own_package {
            return Some(true);
        }
        if *name == "*" || names.contains(name) {
            return Some(false);
        }
        if unsure.iter().any(|comment| mentions::has_word(comment, name)) {
            return None;
        }
        match mentions::of(name, &comments) {
            Mention::Reference => Some(false),
            Mention::None => Some(true),
            Mention::Unsure => None,
        }
    };
    let separator = newlines::guess_separator(input.text);
    let mut text = String::new();
    let mut taken = 0;
    for import in imports {
        if is_unused(import)? {
            text.push_str(&input.text[taken..import.start]);
            let rest = input.text[import.end..].trim_start_matches(' ');
            taken = input.text.len()
                - rest
                    .strip_prefix(separator)
                    .filter(|rest| !rest.is_empty())
                    .unwrap_or(rest)
                    .len();
        }
    }
    text.push_str(&input.text[taken..]);
    Some(text)
}
