//! `isListParent`: whether a GraphQL type is returned as a list somewhere in the program, by a schema decorator
//! (`@Query(() => [Post])`) or by schema text (`posts: [Post!]!`). The names are collected once per run from the
//! program's own files, on the compiler's trees.
use super::written_lists::written_list_parents;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::{Types, is_declaration_file};
use crate::typescript::types::nodes::{NodeTable, ROOT};
use crate::typescript::types::tables::kind as k;
use regex::Regex;
use std::borrow::Cow;
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::LazyLock;

pub const SCHEMA_DECORATORS: [&str; 7] = [
    "Query",
    "Mutation",
    "Subscription",
    "Field",
    "ResolveField",
    "FieldResolver",
    "ResolveProperty",
];
const SPACE: &str = r"[\t\n\x0B\x0C\r \x{A0}\x{1680}\x{2000}-\x{200A}\x{2028}\x{2029}\x{202F}\x{205F}\x{3000}\x{FEFF}]";

static LIST_HINT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!(r"(?:=>|:){SPACE}*\[{SPACE}*[A-Za-z_]")).expect("pattern"));
pub static SDL_LIST: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r":{SPACE}*\[{SPACE}*([A-Za-z_][A-Za-z0-9_]*){SPACE}*(?:!{SPACE}*)?\]"
    ))
    .expect("pattern")
});

#[derive(Default)]
pub struct ListParents(Option<Rc<HashSet<String>>>);

fn identifier(table: &NodeTable, node: u32) -> Option<String> {
    (table.kind(node) == k::IDENTIFIER)
        .then(|| table.text(node).map(Cow::into_owned))
        .flatten()
}

fn is_schema_decorator_call(table: &NodeTable, arrow: u32) -> bool {
    let Some(call) = table
        .parent(arrow)
        .filter(|call| table.kind(*call) == k::CALL_EXPRESSION)
    else {
        return false;
    };
    table.listed(call, "arguments").contains(&arrow)
        && table
            .child(call, "expression")
            .and_then(|callee| identifier(table, callee))
            .is_some_and(|name| SCHEMA_DECORATORS.contains(&name.as_str()))
        && table
            .parent(call)
            .is_some_and(|holder| table.kind(holder) == k::DECORATOR)
}

fn decorated_list_name(table: &NodeTable, node: u32) -> Option<String> {
    if table.kind(node) != k::ARROW_FUNCTION || !is_schema_decorator_call(table, node) {
        return None;
    }
    let body = table.child(node, "body")?;
    let body = if table.kind(body) == k::PARENTHESIZED_EXPRESSION {
        table.child(body, "expression")?
    } else {
        body
    };
    let elements = if table.kind(body) == k::ARRAY_LITERAL_EXPRESSION {
        table.listed(body, "elements")
    } else {
        Vec::new()
    };
    match elements[..] {
        [only] => identifier(table, only),
        _ => None,
    }
}

fn literal_text(table: &NodeTable, node: u32) -> Option<String> {
    match table.kind(node) {
        k::STRING_LITERAL | k::NO_SUBSTITUTION_TEMPLATE_LITERAL => table.text(node).map(Cow::into_owned),
        k::TEMPLATE_EXPRESSION => {
            let head = table
                .child(node, "head")
                .and_then(|head| table.text(head))
                .unwrap_or_default()
                .into_owned();
            let spans = table.listed(node, "templateSpans").into_iter().map(|span| {
                table
                    .child(span, "literal")
                    .and_then(|literal| table.text(literal))
                    .unwrap_or_default()
                    .into_owned()
            });
            Some(std::iter::once(head).chain(spans).collect::<Vec<_>>().join(" "))
        }
        _ => None,
    }
}

fn collect(table: &NodeTable, names: &mut HashSet<String>) {
    let mut pending = vec![ROOT];
    while let Some(node) = pending.pop() {
        names.extend(decorated_list_name(table, node));
        if let Some(text) = literal_text(table, node) {
            names.extend(
                SDL_LIST
                    .captures_iter(&text)
                    .filter_map(|found| found.get(1))
                    .map(|name| name.as_str().to_string()),
            );
        }
        pending.extend(table.children(node));
    }
}

fn is_candidate(path: &str) -> bool {
    !is_declaration_file(path)
        && !path.contains("/node_modules/")
        && std::fs::read(path).is_ok_and(|bytes| LIST_HINT.is_match(&crate::engine::encoding::typescript_lossy(&bytes)))
}

impl Types {
    /// The names of the program, or of the checked file where no types are known; `None` when the compiler gave
    /// no tree for one of the files.
    pub fn list_parents(&mut self, checked: Node) -> Option<Rc<HashSet<String>>> {
        if !self.asks_types() {
            return Some(Rc::new(written_list_parents(checked)));
        }
        let mut kept: ListParents = self.take_store();
        if kept.0.is_none() {
            let mut names = HashSet::new();
            for path in self.program_files().into_iter().filter(|path| is_candidate(path)) {
                let table = self.session.table(&path);
                let table = self.answered(table.map(Some))?;
                collect(&table, &mut names);
                if path != self.file() {
                    self.session.release_table(&path);
                }
            }
            kept.0 = Some(Rc::new(names));
        }
        let names = kept.0.clone();
        self.put_store(kept);
        names
    }
}
