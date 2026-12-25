//! The compiler's tree as `no-unguarded-cyclic-recursion` walks it: nodes of any file of the program, the
//! `forEachChild` descendants of a node in `pos` order, `innermostExpression`, and the compiler's answers about a
//! node.
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::nodes::{NodeTable, ROOT, parse_handle};
use crate::typescript::types::server::{Symbol, Type};
use crate::typescript::types::tables::kind;
use std::rc::Rc;

#[derive(Clone)]
pub struct At {
    pub table: Rc<NodeTable>,
    pub path: Rc<str>,
    pub index: u32,
}

impl At {
    pub fn root(types: &mut Types) -> Option<At> {
        let path: Rc<str> = Rc::from(types.file());
        let table = types.session.table(&path);
        let table = types.answered(table.map(Some))?;
        Some(At {
            table,
            path,
            index: ROOT,
        })
    }

    /// The node a handle of the server names, in the tree of its own file.
    pub fn of_handle(types: &mut Types, handle: &str) -> Option<At> {
        let (index, _, path) = parse_handle(handle)?;
        let table = types.session.table(path);
        let table = types.answered(table.map(Some))?;
        Some(At {
            table,
            path: Rc::from(path),
            index,
        })
    }

    fn at(&self, index: u32) -> At {
        At {
            table: Rc::clone(&self.table),
            path: Rc::clone(&self.path),
            index,
        }
    }

    pub fn kind(&self) -> u32 {
        self.table.kind(self.index)
    }

    pub fn is(&self, kind: u32) -> bool {
        self.kind() == kind
    }

    pub fn child(&self, name: &str) -> Option<At> {
        self.table.child(self.index, name).map(|index| self.at(index))
    }

    pub fn listed(&self, name: &str) -> Vec<At> {
        self.table
            .listed(self.index, name)
            .into_iter()
            .map(|index| self.at(index))
            .collect()
    }

    pub fn parent(&self) -> Option<At> {
        self.table.parent(self.index).map(|index| self.at(index))
    }

    pub fn text(&self) -> String {
        self.table
            .text(self.index)
            .map(|text| text.into_owned())
            .unwrap_or_default()
    }

    pub fn handle(&self) -> String {
        self.table.handle(self.index, &self.path)
    }

    pub fn same(&self, other: &At) -> bool {
        self.index == other.index && self.path == other.path
    }

    /// `descendantsOf`: the node and every node below it that `forEachChild` reaches, sorted by `pos`, a stable
    /// sort of the breadth-first order.
    pub fn descendants(&self) -> Vec<At> {
        let mut found = vec![self.index];
        let mut next = 0;
        while next < found.len() {
            let node = found[next];
            found.extend(self.table.children(node));
            next += 1;
        }
        found.sort_by_key(|index| self.table.pos(*index));
        found.into_iter().map(|index| self.at(index)).collect()
    }
}

fn wrapped(expression: &At) -> Option<At> {
    let wraps = [
        kind::PARENTHESIZED_EXPRESSION,
        kind::NON_NULL_EXPRESSION,
        kind::AS_EXPRESSION,
        kind::AWAIT_EXPRESSION,
    ];
    if wraps.contains(&expression.kind()) {
        expression.child("expression")
    } else {
        None
    }
}

fn fallback_left(expression: &At) -> Option<At> {
    let operator = expression
        .child("operatorToken")
        .filter(|_| expression.is(kind::BINARY_EXPRESSION))?;
    [kind::QUESTION_QUESTION_TOKEN, kind::BAR_BAR_TOKEN]
        .contains(&operator.kind())
        .then(|| expression.child("left"))
        .flatten()
}

/// `unwrap` of `cyclic-steps.mts`: parentheses, `!`, `as`, `await` and the left side of `??` and `||` taken off.
pub fn unwrap(expression: &At) -> At {
    let mut current = expression.clone();
    while let Some(next) = wrapped(&current).or_else(|| fallback_left(&current)) {
        current = next;
    }
    current
}

pub fn symbol_at(types: &mut Types, node: &At) -> Option<Rc<Symbol>> {
    let found = types.session.symbol_at(&node.handle());
    types.answered(found)
}

pub fn same_symbol(types: &mut Types, node: &At, symbol: &Symbol) -> bool {
    symbol_at(types, node).is_some_and(|found| found.id == symbol.id)
}

pub fn type_at(types: &mut Types, node: &At) -> Option<Type> {
    types.type_of(&node.handle())
}

/// The file names of a symbol's declarations, `/` separated.
pub fn declaration_files(symbol: &Symbol) -> Vec<String> {
    symbol
        .declarations
        .iter()
        .filter_map(|declaration| parse_handle(declaration).map(|(_, _, path)| path.replace('\\', "/")))
        .collect()
}

fn is_child(parent: &At, name: &str, node: &At) -> bool {
    parent.child(name).is_some_and(|child| child.same(node))
}

fn is_class_extends(clause: &At) -> bool {
    let class = clause
        .parent()
        .is_some_and(|owner| owner.is(kind::CLASS_DECLARATION) || owner.is(kind::CLASS_EXPRESSION));
    class && !clause.table.data_bit(clause.index, 24)
}

/// The type node a name in a type position stands for: the reference it names (`Map` of `Map<K, V>`, `Type` of
/// `ts.Type`), or an `extends` of an interface and an `implements` (`Set` of `ns.Set` too).
fn type_node_of(identifier: &At) -> Option<At> {
    let parent = identifier.parent()?;
    if parent.is(kind::TYPE_REFERENCE) {
        return is_child(&parent, "typeName", identifier).then_some(parent);
    }
    if parent.is(kind::QUALIFIED_NAME) {
        let reference = parent
            .parent()
            .filter(|reference| reference.is(kind::TYPE_REFERENCE) && is_child(reference, "typeName", &parent))?;
        return is_child(&parent, "right", identifier).then_some(reference);
    }
    let dotted = parent.is(kind::PROPERTY_ACCESS_EXPRESSION) && is_child(&parent, "name", identifier);
    let named = if dotted { parent } else { identifier.clone() };
    let heritage = named.parent().filter(|heritage| {
        heritage.is(kind::EXPRESSION_WITH_TYPE_ARGUMENTS) && is_child(heritage, "expression", &named)
    })?;
    let clause = heritage.parent().filter(|clause| clause.is(kind::HERITAGE_CLAUSE))?;
    (!is_class_extends(&clause)).then_some(heritage)
}

/// `getTypeAtLocation` of a name as TypeScript 5 answers it. TypeScript 7 gives the error type for a name in a
/// type position; TypeScript 5 gives the declared type of what it names, which is the type of the reference.
pub fn type_of_name(types: &mut Types, identifier: &At) -> Option<Type> {
    match type_node_of(identifier) {
        Some(reference) => types.type_from_node(&reference.handle()),
        None => type_at(types, identifier),
    }
}
