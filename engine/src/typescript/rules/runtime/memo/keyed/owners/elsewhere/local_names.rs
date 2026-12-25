//! Ported from `elsewhere/local-names.mts`: the uses of a name inside the function that declares it.
use super::calls::{function_around, is_call, is_inline};
use crate::typescript::rules::effects::views::At;
use crate::typescript::rules::program_index::nodes::descendants;
use crate::typescript::types::tables::kind as k;
use std::collections::HashMap;
use std::rc::Rc;

const NAMED: [u32; 4] = [
    k::VARIABLE_DECLARATION,
    k::BINDING_ELEMENT,
    k::PARAMETER,
    k::FUNCTION_DECLARATION,
];
const KEYED: [u32; 4] = [
    k::PROPERTY_ACCESS_EXPRESSION,
    k::PROPERTY_ASSIGNMENT,
    k::PROPERTY_SIGNATURE,
    k::METHOD_SIGNATURE,
];
const LOOPS: [u32; 5] = [
    k::DO_STATEMENT,
    k::FOR_IN_STATEMENT,
    k::FOR_OF_STATEMENT,
    k::FOR_STATEMENT,
    k::WHILE_STATEMENT,
];
const MADE: [u32; 3] = [
    k::NEW_EXPRESSION,
    k::ARRAY_LITERAL_EXPRESSION,
    k::OBJECT_LITERAL_EXPRESSION,
];

fn functions_between(node: &At, outer: &At) -> Vec<At> {
    std::iter::successors(function_around(node), function_around)
        .take_while(|function| !function.same(outer))
        .collect()
}

fn is_breakable(node: &At) -> bool {
    LOOPS.contains(&node.kind()) || node.is(k::SWITCH_STATEMENT)
}

fn leaves_loop(node: &At, around: &At) -> bool {
    let leaves = match node.kind() {
        k::RETURN_STATEMENT => true,
        k::BREAK_STATEMENT => {
            node.child("label").is_some()
                || node
                    .chain()
                    .find(is_breakable)
                    .is_some_and(|broken| broken.same(around))
        }
        _ => false,
    };
    leaves && same_function(node, around)
}

fn same_function(node: &At, other: &At) -> bool {
    match (function_around(node), function_around(other)) {
        (Some(one), Some(two)) => one.same(&two),
        (one, two) => one.is_none() && two.is_none(),
    }
}

fn is_endless_loop(node: &At) -> bool {
    is_endless(node) && !descendants(node).iter().any(|each| leaves_loop(each, node))
}

fn is_endless(node: &At) -> bool {
    match node.kind() {
        k::WHILE_STATEMENT | k::DO_STATEMENT => node
            .child("expression")
            .is_some_and(|condition| condition.is(k::TRUE_KEYWORD)),
        k::FOR_STATEMENT => node.child("condition").is_none(),
        k::FOR_OF_STATEMENT => node.child("awaitModifier").is_some(),
        _ => false,
    }
}

fn is_in_endless_loop(node: &At, scope: &At) -> bool {
    node.chain()
        .take_while(|ancestor| !ancestor.same(scope))
        .any(|ancestor| is_endless_loop(&ancestor))
}

fn is_key_or_declared(name: &At) -> bool {
    let Some(parent) = name.parent() else { return false };
    parent.is(k::BINDING_ELEMENT)
        || ((NAMED.contains(&parent.kind()) || KEYED.contains(&parent.kind()))
            && parent.child("name").is_some_and(|child| child.same(name)))
}

/// What one function declares and uses by name, read once.
struct ScopeNames {
    scope: At,
    declared: HashMap<String, At>,
    used: HashMap<String, Vec<At>>,
}

impl ScopeNames {
    fn read(scope: At) -> Self {
        let (mut declared, mut used) = (HashMap::new(), HashMap::<String, Vec<At>>::new());
        for node in descendants(&scope) {
            let own = |node: &At| function_around(node).is_some_and(|function| function.same(&scope));
            let name = if NAMED.contains(&node.kind()) {
                node.child("name").and_then(|child| child.identifier())
            } else {
                None
            };
            if let Some(name) = name.filter(|_| own(&node)) {
                declared.entry(name).or_insert_with(|| node.clone());
            }
            if let Some(text) = node.identifier().filter(|_| !is_key_or_declared(&node)) {
                used.entry(text).or_default().push(node);
            }
        }
        ScopeNames { scope, declared, used }
    }

    /// `heldUses`: the uses of a name and the functions that hold on to them; `None` when one runs forever.
    fn held_uses(&self, name: &str) -> Option<Rc<[At]>> {
        let uses = self.used.get(name).map(Vec::as_slice).unwrap_or_default();
        if uses.iter().any(|used| is_in_endless_loop(used, &self.scope)) {
            return None;
        }
        Some(
            uses.iter()
                .flat_map(|used| std::iter::once(used.clone()).chain(functions_between(used, &self.scope)))
                .collect(),
        )
    }
}

/// The functions of one file that were read, by the index of their node.
#[derive(Default)]
pub struct LocalNames {
    scopes: HashMap<u32, Rc<ScopeNames>>,
    held: HashMap<(u32, String), Option<Rc<[At]>>>,
    /// Whether the type of a node is plain data, by its index: many created values can pass the same node.
    pub plain: HashMap<u32, bool>,
}

impl LocalNames {
    fn names_of(&mut self, scope: At) -> Rc<ScopeNames> {
        Rc::clone(
            self.scopes
                .entry(scope.index)
                .or_insert_with(|| Rc::new(ScopeNames::read(scope))),
        )
    }

    fn declaration_for(&mut self, near: &At, name: &str) -> Option<(Rc<ScopeNames>, At)> {
        std::iter::successors(function_around(near), function_around).find_map(|scope| {
            let names = self.names_of(scope);
            let declaration = names.declared.get(name).cloned()?;
            Some((names, declaration))
        })
    }

    /// `usesOf`; `None` when the name lives on.
    pub fn uses_of(&mut self, name: &str, near: &At) -> Option<Rc<[At]>> {
        let (names, _) = self.declaration_for(near, name)?;
        self.held
            .entry((names.scope.index, name.to_string()))
            .or_insert_with(|| names.held_uses(name))
            .clone()
    }

    /// `isMadeHere`: a local variable that starts as a new object, a list or an object literal.
    pub fn is_made_here(&mut self, name: &At) -> bool {
        let declared = name.identifier().and_then(|text| self.declaration_for(name, &text));
        let variable = declared
            .map(|(_, declaration)| declaration)
            .filter(|found| found.is(k::VARIABLE_DECLARATION));
        variable
            .and_then(|found| found.child("initializer"))
            .is_some_and(is_new)
    }

    /// `isOuter`: a chain that starts at a name no function around it declares.
    pub fn is_outer(&mut self, value: &At) -> bool {
        let start = start_of(value.clone());
        start
            .identifier()
            .is_some_and(|name| self.declaration_for(&start, &name).is_none())
    }

    /// `isClosure`: a function written in place, or the name of a local one.
    pub fn is_closure(&mut self, value: &At) -> bool {
        let Some(name) = value.identifier() else {
            return is_inline(value);
        };
        let Some((_, declaration)) = self.declaration_for(value, &name) else {
            return false;
        };
        let holds_function = || {
            declaration
                .child("initializer")
                .is_some_and(|initializer| is_inline(&initializer))
        };
        declaration.is(k::FUNCTION_DECLARATION) || (declaration.is(k::VARIABLE_DECLARATION) && holds_function())
    }
}

/// `boundNames`: the names a variable, a parameter or a pattern declares.
pub fn bound_names(pattern: &At) -> Vec<String> {
    if let Some(name) = pattern.identifier() {
        return vec![name];
    }
    let elements = pattern
        .listed("elements")
        .into_iter()
        .filter(|element| element.is(k::BINDING_ELEMENT));
    elements
        .filter_map(|element| element.child("name"))
        .flat_map(|name| bound_names(&name))
        .collect()
}

fn is_option(value: &At) -> bool {
    value.is(k::PROPERTY_ASSIGNMENT) || value.is(k::SHORTHAND_PROPERTY_ASSIGNMENT)
}

/// `argumentFor`: the object literal of an option that is given to a call, or the value itself.
pub fn argument_for(value: &At) -> At {
    let literal = value.parent().filter(|_| is_option(value));
    literal
        .filter(|literal| literal.parent().is_some_and(|parent| is_call(&parent)))
        .unwrap_or_else(|| value.clone())
}

fn key_of(element: &At) -> Option<String> {
    element.child("propertyName").or_else(|| element.child("name"))?.text()
}

/// `nameInside`: the name a function gives the option, or the name or pattern of the whole parameter.
pub fn name_inside(value: &At, parameter: &At) -> Option<At> {
    let name = parameter.child("name")?;
    if !is_option(value) || !name.is(k::OBJECT_BINDING_PATTERN) {
        return Some(name);
    }
    let key = value.child("name").and_then(|key| key.text());
    let takes = |element: &At| element.child("dotDotDotToken").is_none() && key.is_some() && key_of(element) == key;
    name.listed("elements")
        .iter()
        .find(|element| takes(element))
        .and_then(|element| element.child("name"))
        .or(Some(name))
}

/// `isNew`: a new object, a list or an object literal, or a chain of calls on one.
pub fn is_new(value: At) -> bool {
    MADE.contains(&start_of(value).kind())
}

fn start_of(value: At) -> At {
    let mut current = value;
    while current.is(k::PROPERTY_ACCESS_EXPRESSION) || current.is(k::CALL_EXPRESSION) {
        let Some(inner) = current.child("expression") else {
            break;
        };
        current = inner;
    }
    current
}
