use crate::engine::source::{SourceFile, named_children, parent, walk};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use tree_sitter::Node;

pub enum Source<'t> {
    Typed(Node<'t>),
    Valued(Node<'t>),
    Unknown,
}

pub struct Binding<'t> {
    pub source: Source<'t>,
    pub opened: usize,
}

const OPENING: &[&str] = &["Some", "Ok"];
const SEE_THROUGH: &[&str] = &[
    "mut_pattern",
    "ref_pattern",
    "reference_pattern",
    "match_pattern",
    "parenthesized_pattern",
];

fn opened(file: &SourceFile, pattern: Node, name: &str) -> Option<Option<usize>> {
    let inside = || {
        named_children(pattern)
            .into_iter()
            .filter(|child| child.kind() != "mutable_specifier")
    };
    match pattern.kind() {
        "identifier" => (file.text_of(pattern) == name).then_some(Some(0)),
        "tuple_struct_pattern" => {
            let kind = pattern.child_by_field_name("type");
            let opens = kind.is_some_and(|kind| OPENING.contains(&file.text_of(kind)));
            let found = inside().skip(1).find_map(|inner| opened(file, inner, name))?;
            Some(found.filter(|_| opens).map(|count| count + 1))
        }
        kind if SEE_THROUGH.contains(&kind) => inside().find_map(|inner| opened(file, inner, name)),
        _ => {
            let mut binds = false;
            walk(pattern, |leaf| {
                let named = matches!(leaf.kind(), "identifier" | "shorthand_field_identifier");
                binds |= named && file.text_of(leaf) == name;
            });
            binds.then_some(None)
        }
    }
}

fn bound<'t>(file: &SourceFile, pattern: Option<Node>, source: Source<'t>, name: &str) -> Option<Binding<'t>> {
    opened(file, pattern?, name).map(|count| match count {
        Some(opened) => Binding { source, opened },
        None => Binding {
            source: Source::Unknown,
            opened: 0,
        },
    })
}

fn valued(node: Option<Node>) -> Source {
    node.map_or(Source::Unknown, Source::Valued)
}

fn stated<'t>(file: &SourceFile, statement: Node<'t>, name: &str) -> Option<Binding<'t>> {
    if statement.kind() != "let_declaration" {
        let named = statement
            .child_by_field_name("name")
            .is_some_and(|found| file.text_of(found) == name);
        return named.then_some(Binding {
            source: Source::Unknown,
            opened: 0,
        });
    }
    let source = match statement.child_by_field_name("type") {
        Some(kind) => Source::Typed(kind),
        None => valued(statement.child_by_field_name("value")),
    };
    bound(file, statement.child_by_field_name("pattern"), source, name)
}

fn conditioned<'t>(file: &SourceFile, condition: Node<'t>, before: usize, name: &str) -> Option<Binding<'t>> {
    match condition.kind() {
        "let_condition" if condition.end_byte() <= before => {
            let source = valued(condition.child_by_field_name("value"));
            bound(file, condition.child_by_field_name("pattern"), source, name)
        }
        "let_chain" => named_children(condition)
            .into_iter()
            .rev()
            .find_map(|part| conditioned(file, part, before, name)),
        _ => None,
    }
}

fn parameters<'t>(file: &SourceFile, function: Node<'t>, name: &str) -> Option<Binding<'t>> {
    named_children(function.child_by_field_name("parameters")?)
        .into_iter()
        .find_map(|parameter| {
            let pattern = parameter.child_by_field_name("pattern").or(Some(parameter));
            let source = parameter
                .child_by_field_name("type")
                .map_or(Source::Unknown, Source::Typed);
            bound(file, pattern, source, name)
        })
}

#[derive(Default)]
pub struct Scopes<'t> {
    blocks: RefCell<HashMap<usize, Rc<Named<'t>>>>,
}

type Named<'t> = HashMap<String, Vec<Node<'t>>>;

fn names<'t>(file: &SourceFile, block: Node<'t>) -> Named<'t> {
    let mut found: Named = HashMap::new();
    for statement in named_children(block) {
        let mut add = |leaf: Node| {
            let held = found.entry(file.text_of(leaf).to_string()).or_default();
            if held.last() != Some(&statement) {
                held.push(statement);
            }
        };
        match statement
            .child_by_field_name("pattern")
            .filter(|_| statement.kind() == "let_declaration")
        {
            Some(pattern) => walk(pattern, |leaf| {
                if matches!(leaf.kind(), "identifier" | "shorthand_field_identifier") {
                    add(leaf);
                }
            }),
            None => statement.child_by_field_name("name").into_iter().for_each(add),
        }
    }
    found
}

impl<'t> Scopes<'t> {
    fn named(&self, file: &SourceFile, block: Node<'t>) -> Rc<Named<'t>> {
        let mut known = self.blocks.borrow_mut();
        known
            .entry(block.start_byte())
            .or_insert_with(|| Rc::new(names(file, block)))
            .clone()
    }

    pub fn local(&self, file: &SourceFile, at: Node<'t>, name: &str) -> bool {
        let declares = |block: Node<'t>| {
            let named = self.named(file, block);
            named
                .get(name)
                .is_some_and(|held| held.iter().any(|statement| statement.kind() != "let_declaration"))
        };
        let blocks = std::iter::successors(Some(at), |inner| parent(*inner)).filter(|inner| inner.kind() == "block");
        blocks.into_iter().any(declares)
    }

    fn stated(&self, file: &SourceFile, block: Node<'t>, from: Node<'t>, name: &str) -> Option<Binding<'t>> {
        let named = self.named(file, block);
        let before = |held: &&Node| held.end_byte() <= from.start_byte() || held.kind().ends_with("_item");
        named
            .get(name)?
            .iter()
            .rev()
            .filter(before)
            .find_map(|held| stated(file, *held, name))
    }

    pub fn binding(&self, file: &SourceFile, node: Node<'t>, name: &str) -> Option<Binding<'t>> {
        let mut from = node;
        while let Some(scope) = parent(from) {
            let found = match scope.kind() {
                "block" => self.stated(file, scope, from, name),
                _ => binding_at(file, scope, from, name),
            };
            if found.is_some() || scope.kind().ends_with("_item") {
                return found;
            }
            from = scope;
        }
        None
    }
}

fn binding_at<'t>(file: &SourceFile, scope: Node<'t>, from: Node<'t>, name: &str) -> Option<Binding<'t>> {
    match scope.kind() {
        "if_expression" | "while_expression" => {
            let otherwise = scope.child_by_field_name("alternative") == Some(from);
            let condition = scope.child_by_field_name("condition").filter(|_| !otherwise)?;
            conditioned(file, condition, from.start_byte(), name)
        }
        "let_chain" => conditioned(file, scope, from.start_byte(), name),
        "for_expression" if scope.child_by_field_name("body") == Some(from) => {
            bound(file, scope.child_by_field_name("pattern"), Source::Unknown, name)
        }
        "match_arm" => {
            let matched = parent(scope)
                .and_then(parent)
                .and_then(|outer| outer.child_by_field_name("value"));
            let pattern = scope.child_by_field_name("pattern")?;
            let guard = pattern.child_by_field_name("condition");
            let guarded = guard.and_then(|guard| conditioned(file, guard, from.start_byte(), name));
            let inside = named_children(pattern).into_iter().filter(|part| Some(*part) != guard);
            guarded.or_else(|| {
                inside
                    .into_iter()
                    .find_map(|part| bound(file, Some(part), valued(matched), name))
            })
        }
        "closure_expression" | "function_item" => parameters(file, scope, name),
        _ => None,
    }
}
