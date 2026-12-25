//! Where the variables, functions and methods of a file are used, by name.
use super::reads::{below, is_member_name};
use super::syntax::{text, unwrap_expression};
use crate::typescript::types::nodes::{NodeTable, ROOT};
use crate::typescript::types::tables::kind as K;
use std::cell::OnceCell;
use std::collections::HashMap;

pub const ASSIGNING: [u32; 4] = [
    K::EQUALS_TOKEN,
    K::AMPERSAND_AMPERSAND_EQUALS_TOKEN,
    K::BAR_BAR_EQUALS_TOKEN,
    K::QUESTION_QUESTION_EQUALS_TOKEN,
];

pub struct Uses<'t> {
    pub table: &'t NodeTable,
    nodes: &'t [u32],
    by_name: OnceCell<HashMap<String, Vec<u32>>>,
}

pub fn is_function(kind: u32) -> bool {
    matches!(
        kind,
        K::ARROW_FUNCTION
            | K::FUNCTION_EXPRESSION
            | K::FUNCTION_DECLARATION
            | K::METHOD_DECLARATION
            | K::GET_ACCESSOR
            | K::CONSTRUCTOR
    )
}

fn function_around(table: &NodeTable, node: u32) -> u32 {
    std::iter::successors(table.parent(node), |node| table.parent(*node))
        .find(|node| is_function(table.kind(*node)))
        .unwrap_or(ROOT)
}

fn contains(table: &NodeTable, outer: u32, inner: u32) -> bool {
    std::iter::successors(Some(inner), |node| table.parent(*node)).any(|node| node == outer)
}

/// The function whose variable `name` declares, when it is the name of a local variable or function.
fn declared_in(table: &NodeTable, name: u32) -> Option<u32> {
    let declaration = table
        .parent(name)
        .filter(|parent| table.child(*parent, "name") == Some(name))?;
    matches!(
        table.kind(declaration),
        K::VARIABLE_DECLARATION | K::FUNCTION_DECLARATION
    )
    .then(|| function_around(table, declaration))
}

fn is_html_tag(table: &NodeTable, name: u32) -> bool {
    table.parent(name).is_some_and(|element| {
        matches!(
            table.kind(element),
            K::JSX_OPENING_ELEMENT | K::JSX_CLOSING_ELEMENT | K::JSX_SELF_CLOSING_ELEMENT
        ) && table.child(element, "tagName") == Some(name)
    }) && text(table, name).starts_with(|first: char| first.is_ascii_lowercase())
}

/// The value that an assignment to the variable at `node` gives it.
fn assigned_at(table: &NodeTable, node: u32) -> Option<u32> {
    let assignment = table
        .parent(node)
        .filter(|parent| table.kind(*parent) == K::BINARY_EXPRESSION)?;
    let operator = table
        .child(assignment, "operatorToken")
        .map(|operator| table.kind(operator));
    let is_assigned = operator.is_some_and(|operator| ASSIGNING.contains(&operator));
    (is_assigned && table.child(assignment, "left") == Some(node)).then(|| table.child(assignment, "right"))?
}

fn is_exported(table: &NodeTable, name: u32) -> bool {
    std::iter::successors(table.parent(name), |node| table.parent(*node))
        .take_while(|node| {
            matches!(
                table.kind(*node),
                K::VARIABLE_DECLARATION
                    | K::VARIABLE_DECLARATION_LIST
                    | K::VARIABLE_STATEMENT
                    | K::FUNCTION_DECLARATION
            )
        })
        .any(|node| table.has_modifier(node, K::EXPORT_KEYWORD))
}

impl<'t> Uses<'t> {
    pub fn new(table: &'t NodeTable, nodes: &'t [u32]) -> Uses<'t> {
        Uses {
            table,
            nodes,
            by_name: OnceCell::new(),
        }
    }

    fn named(&self, name: &str) -> &[u32] {
        let index = self.by_name.get_or_init(|| {
            let mut index: HashMap<String, Vec<u32>> = HashMap::new();
            let exports = self
                .nodes
                .iter()
                .filter(|node| self.table.kind(**node) == K::EXPORT_DECLARATION);
            let exported = exports.flat_map(|node| below(self.table, *node));
            for node in self.nodes.iter().copied().chain(exported) {
                if self.table.kind(node) == K::IDENTIFIER {
                    index.entry(text(self.table, node)).or_default().push(node);
                }
            }
            index
        });
        index.get(name).map(Vec::as_slice).unwrap_or_default()
    }

    /// The declared name of the variable or function that `at` names, and the function it is declared in.
    fn declaration_of(&self, at: u32) -> Option<(u32, u32)> {
        let found = self.named(&text(self.table, at)).iter();
        let declarations = found.filter_map(|name| declared_in(self.table, *name).map(|scope| (*name, scope)));
        declarations
            .filter(|(_, scope)| contains(self.table, *scope, at))
            .max_by_key(|(_, scope)| self.table.pos(*scope))
    }

    /// Whether every value of the variable that `at` names is a list written where it is given, so that no other name
    /// stands for the same list before.
    pub fn holds_only_new_lists(&self, at: u32) -> bool {
        let declaration = self.declaration_of(at).and_then(|(name, _)| self.table.parent(name));
        let first = declaration.and_then(|declaration| self.table.child(declaration, "initializer"));
        let later = self.of_variable(at).unwrap_or_default();
        let mut values = first
            .into_iter()
            .chain(later.into_iter().filter_map(|use_| assigned_at(self.table, use_)));
        let is_new = |value| self.table.kind(unwrap_expression(self.table, value)) == K::ARRAY_LITERAL_EXPRESSION;
        values.next().is_some_and(is_new) && values.all(is_new)
    }

    /// Every use of the variable or function that `at` names, or nothing when other files or callers may use it too.
    pub fn of_variable(&self, at: u32) -> Option<Vec<u32>> {
        let found = self.named(&text(self.table, at));
        let (name, scope) = self.declaration_of(at)?;
        let uses = found.iter().copied().filter(|node| {
            declared_in(self.table, *node).is_none()
                && !is_member_name(self.table, *node)
                && !is_html_tag(self.table, *node)
                && contains(self.table, scope, *node)
        });
        (!is_exported(self.table, name)).then(|| uses.collect())
    }

    /// Every `this.name` in the class of a method or field, or nothing when only other code calls it.
    pub fn of_member(&self, member: u32) -> Option<Vec<u32>> {
        let class = self.table.parent(member)?;
        let name = self
            .table
            .child(member, "name")
            .filter(|name| self.table.kind(*name) == K::IDENTIFIER)?;
        let accesses = self
            .named(&text(self.table, name))
            .iter()
            .filter_map(|node| self.table.parent(*node));
        let own: Vec<u32> = accesses
            .filter(|access| {
                self.table.kind(*access) == K::PROPERTY_ACCESS_EXPRESSION
                    && self
                        .table
                        .child(*access, "expression")
                        .is_some_and(|owner| self.table.kind(owner) == K::THIS_KEYWORD)
                    && contains(self.table, class, *access)
            })
            .collect();
        (!own.is_empty()).then_some(own)
    }
}
