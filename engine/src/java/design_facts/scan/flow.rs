//! Which arm of which condition a call sits in, and where among the statements.
use crate::java::design_facts::ast::{Ast, Id, Kind};
use std::collections::{HashMap, HashSet};

fn arrow_cases<'a>(ast: &'a Ast, id: Id) -> &'a [Id] {
    match ast.kind(id) {
        Kind::Switch(_, cases)
            if cases
                .first()
                .is_some_and(|case| matches!(ast.kind(*case), Kind::Case { rule: true, .. })) =>
        {
            cases
        }
        _ => &[],
    }
}

/// The conditionals of a method body, numbered in source order.
pub(super) struct Branches {
    ordinals: HashMap<Id, usize>,
    root: Id,
}

impl Branches {
    pub(super) fn new(ast: &Ast, root: Id) -> Branches {
        let mut ordinals = HashMap::new();
        number(ast, root, &mut ordinals);
        Branches { ordinals, root }
    }

    /// The arms around the last node of a path.
    pub(super) fn of(&self, ast: &Ast, path: &[Id]) -> Vec<String> {
        let mut markers = Vec::new();
        let mut at = path.len().saturating_sub(1);
        while at > 0 && path[at] != self.root {
            let (parent, child) = (path[at - 1], path[at]);
            let arm = match ast.kind(parent) {
                Kind::If(_, then, otherwise) if child == *then || Some(child) == *otherwise => {
                    Some(if child == *then { "then" } else { "else" }.to_string())
                }
                Kind::Conditional(_, yes, no) if child == *yes || child == *no => {
                    Some(if child == *yes { "then" } else { "else" }.to_string())
                }
                _ => arrow_cases(ast, parent)
                    .iter()
                    .position(|case| *case == child)
                    .map(|index| index.to_string()),
            };
            if let Some(arm) = arm {
                markers.push(format!("{}:{arm}", self.ordinals[&parent]));
            }
            at -= 1;
        }
        markers.reverse();
        markers
    }
}

fn number(ast: &Ast, id: Id, ordinals: &mut HashMap<Id, usize>) {
    if matches!(ast.kind(id), Kind::If(..) | Kind::Conditional(..)) || !arrow_cases(ast, id).is_empty() {
        ordinals.insert(id, ordinals.len());
    }
    ast.children(id, &mut |child| number(ast, child, ordinals));
}

#[derive(Default)]
pub(super) struct Statements {
    places: HashMap<Id, String>,
    joined: HashSet<Id>,
    lists: usize,
    index: usize,
}

impl Statements {
    pub(super) fn enter(&mut self, ast: &Ast, holder: Id, statements: &[Id]) {
        if !self.joined.contains(&holder) {
            self.index = 0;
            self.lists += 1;
            self.walk(ast, statements);
        }
    }

    pub(super) fn place_of(&self, call: Id) -> Option<String> {
        self.places.get(&call).cloned()
    }

    fn walk(&mut self, ast: &Ast, statements: &[Id]) {
        for statement in statements {
            match ast.kind(*statement) {
                Kind::Try { block, finally, .. } => {
                    self.join(ast, Some(*block));
                    self.join(ast, *finally);
                }
                Kind::Empty => {}
                kind => {
                    if let Kind::Statement(expression) = kind {
                        self.places
                            .insert(*expression, format!("{}:{}", self.lists, self.index));
                    }
                    self.index += 1;
                }
            }
        }
    }

    fn join(&mut self, ast: &Ast, block: Option<Id>) {
        if let Some(block) = block
            && let Kind::Block(statements) = ast.kind(block)
        {
            self.joined.insert(block);
            self.walk(ast, statements);
        }
    }
}
