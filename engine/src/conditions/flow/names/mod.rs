//! Which names of a unit keep one value, which a call may change, and which hold whole numbers.
pub mod shadowing;

use super::loops::is_integer_loop;
use crate::conditions::facts::effects::{names_of, written_names};
use crate::conditions::node::{Names, Text, Tree, each};
use crate::conditions::reading::types::declares;
use crate::conditions::widths::go;
use rustc_hash::FxHashMap;

fn within_lambdas<'n>(tree: &'n Tree, visit: &mut impl FnMut(&'n Tree)) {
    each(tree, &mut |node| {
        if node.is("lambda") {
            each(node, visit);
        }
    });
}

/// The names that are set at most once and that no lambda and no address can change.
pub fn stable_names(tree: &Tree) -> Names {
    let mut writes = FxHashMap::<Text, usize>::default();
    let mut bound = Names::default();
    let mut changeable = Vec::new();
    each(tree, &mut |node| {
        let mut written = Vec::new();
        written_names(node, &mut written);
        for name in written {
            *writes.entry(name).or_default() += 1;
        }
        if let Some(name) = node.value.as_ref().filter(|_| node.is("name")) {
            if node.binding == Some("bound") {
                bound.insert(name.clone());
            }
            if node.address_taken {
                changeable.push(name.clone());
            }
        }
    });
    within_lambdas(tree, &mut |node| written_names(node, &mut changeable));
    for name in changeable {
        bound.remove(&name);
    }
    bound.retain(|name| writes.get(name).copied().unwrap_or(0) <= 1);
    bound
}

/// The names from outside the unit, and those that a lambda or an address lets out of it.
pub fn mutable_names(tree: &Tree) -> Names {
    let mut names = Names::default();
    each(tree, &mut |node| {
        let name = node.value.as_ref().filter(|_| node.is("name"));
        if let Some(name) = name.filter(|_| node.binding != Some("bound") || node.address_taken) {
            names.insert(name.clone());
        }
    });
    within_lambdas(tree, &mut |node| {
        if let Some(name) = node.value.as_ref().filter(|_| node.is_bound()) {
            names.insert(name.clone());
        }
    });
    names
}

pub fn declared_names(root: &Tree) -> Names {
    let mut names = Names::default();
    each(root, &mut |node| {
        if let Some(target) = node.children.get(1).filter(|_| declares(node)) {
            names.extend(names_of(target));
        }
    });
    names
}

/// The parameters that nothing assigns a new value.
pub fn parameters_of(tree: &Tree) -> Names {
    let mut parameters = Names::default();
    let mut assigned = Vec::new();
    each(tree, &mut |node| {
        if matches!(node.kind, "assign" | "update") {
            written_names(node, &mut assigned);
        }
        let name = node
            .children
            .get(1)
            .filter(|name| node.is("parameter") && name.is("name"));
        parameters.extend(name.and_then(|name| name.value.clone()));
    });
    for name in assigned {
        parameters.remove(&name);
    }
    parameters
}

pub fn is_integer_type(name: &str) -> bool {
    matches!(
        name,
        "int" | "long" | "short" | "byte" | "Int" | "Long" | "Short" | "Byte"
    ) || go::width_of(name).is_some()
}

/// The names that every declaration makes a whole number.
pub fn integer_names(tree: &Tree) -> Names {
    let (mut integers, mut others) = (Names::default(), Names::default());
    each(tree, &mut |node| {
        let target = node
            .children
            .get(1)
            .filter(|target| declares(node) && target.is("name"));
        let Some(name) = target.and_then(|target| target.value.as_ref()) else {
            return;
        };
        let of = node.first();
        let is_integer = of.is("type") && of.value.as_deref().is_some_and(is_integer_type);
        let names = if is_integer || is_integer_loop(node) {
            &mut integers
        } else {
            &mut others
        };
        names.insert(name.clone());
    });
    integers.retain(|name| !others.contains(name));
    integers
}
