//! What an access call asks for, and whether two of them surely ask for something else.
use super::values::Constants;
use crate::engine::source::{SourceFile, named_children};
use std::collections::BTreeSet;
use tree_sitter::Node;

const ROLE_CALLS: [&str; 4] = ["hasRole", "hasAnyRole", "hasAuthority", "hasAnyAuthority"];
const PLAIN_CALLS: [&str; 6] = [
    "permitAll",
    "denyAll",
    "authenticated",
    "fullyAuthenticated",
    "anonymous",
    "rememberMe",
];
const OTHER_CALLS: [&str; 2] = ["access", "hasIpAddress"];

pub enum Access {
    Plain(String),
    /// The authorities without the `ROLE_` prefix, and whether every one of them was read.
    Authorities(BTreeSet<String>, bool),
    /// An expression or a manager whose meaning is not read.
    Other(String),
}

impl Access {
    pub fn of<'t>(file: &SourceFile, constants: &Constants<'t>, name: &str, arguments: &[Node<'t>]) -> Option<Access> {
        if PLAIN_CALLS.contains(&name) {
            return Some(Access::Plain(name.to_string()));
        }
        if OTHER_CALLS.contains(&name) {
            let texts: Vec<&str> = arguments.iter().map(|argument| file.text_of(*argument)).collect();
            return Some(Access::Other(format!("{name}({})", texts.join(","))));
        }
        if !ROLE_CALLS.contains(&name) {
            return None;
        }
        let mut wanted = BTreeSet::new();
        let mut complete = true;
        for argument in arguments.iter().flat_map(|argument| elements(*argument)) {
            match constants.strings(file, argument) {
                Some(values) => wanted.extend(values.iter().map(|value| value.trim_start_matches("ROLE_").to_string())),
                None => complete = false,
            }
        }
        Some(Access::Authorities(wanted, complete))
    }

    /// Whether the two can never be the same requirement. An unread part counts as possibly the same.
    pub fn differs(&self, other: &Access) -> bool {
        match (self, other) {
            (Access::Plain(one), Access::Plain(two)) => one != two,
            (Access::Plain(_), Access::Authorities(..)) | (Access::Authorities(..), Access::Plain(_)) => true,
            (Access::Authorities(one, read), Access::Authorities(two, also_read)) => *read && *also_read && one != two,
            (Access::Plain(plain), Access::Other(text)) | (Access::Other(text), Access::Plain(plain)) => {
                plain == "permitAll"
                    && ["hasRole", "hasAnyRole", "Authority", "hasIpAddress"]
                        .iter()
                        .any(|part| text.contains(part))
            }
            _ => false,
        }
    }
}

fn elements(argument: Node) -> Vec<Node> {
    match argument.kind() {
        "array_creation_expression" => argument
            .child_by_field_name("value")
            .map_or_else(|| vec![argument], elements),
        "array_initializer" => named_children(argument),
        _ => vec![argument],
    }
}
