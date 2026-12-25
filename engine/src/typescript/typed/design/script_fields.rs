//! Fields a JavaScript file gives a class outside the usual `this.total = 0`, in the few forms the Node check
//! and TypeScript 7 read differently. The Node check judges a project that has one.
use super::syntax::{T, enclosing_closure, expression, heritage_clauses, is_access, is_class_like, is_plain_assignment, own_text, unwrap};
use crate::typescript::types::nodes::{NodeTable, ROOT};
use crate::typescript::types::tables::kind as K;
use std::collections::HashSet;
use std::rc::Rc;

fn has_name(t: T, node: u32, name: &str) -> bool {
    t.kind(node) == K::IDENTIFIER && own_text(t, node) == name
}

fn is_in_class(t: T, node: u32) -> bool {
    std::iter::successors(t.parent(node), |above| t.parent(*above)).any(|above| is_class_like(t.kind(above)))
}

/// The object of the member an assignment writes: `self` in `self.total = 0`.
fn written_object(t: T, assignment: u32) -> Option<u32> {
    let member = t.child(assignment, "left").filter(|member| is_plain_assignment(t, *member) && is_access(t.kind(*member)))?;
    expression(t, member)
}

/// `const self = this; self.total = 0`: a field of the class in the Node check only.
fn renames_this(t: T, declaration: u32) -> bool {
    let is_this = t.child(declaration, "initializer").is_some_and(|value| t.kind(unwrap(t, value)) == K::THIS_KEYWORD);
    let Some(name) = t.child(declaration, "name").filter(|_| is_this && is_in_class(t, declaration)).map(|name| own_text(t, name)) else { return false };
    let place = enclosing_closure(t, declaration);
    (declaration..t.count()).any(|node| written_object(t, node).is_some_and(|object| has_name(t, object, &name)) && enclosing_closure(t, node) == place)
}

fn is_constant(t: T, name: &str) -> bool {
    (ROOT..t.count()).any(|node| {
        t.kind(node) == K::VARIABLE_DECLARATION
            && t.child(node, "initializer").is_some()
            && t.child(node, "name").is_some_and(|declared| has_name(t, declared, name))
            && t.parent(node).is_some_and(|list| t.node_text(list).starts_with("const"))
    })
}

/// `this[KEY] = 0` with a constant or a symbol for a name: the compilers name the field differently.
fn is_named_by_constant(t: T, assignment: u32) -> bool {
    let of_this = written_object(t, assignment).is_some_and(|object| t.kind(object) == K::THIS_KEYWORD);
    let key = t.child(assignment, "left").filter(|_| of_this).and_then(|member| t.child(member, "argumentExpression"));
    key.is_some_and(|key| match t.kind(key) {
        K::IDENTIFIER => is_constant(t, &own_text(t, key)),
        K::PROPERTY_ACCESS_EXPRESSION => t.node_text(key).starts_with("Symbol."),
        _ => false,
    })
}

/// The class or function a statement such as `Cart.prototype.total = 0` adds a member to.
fn extended_name(t: T, member: u32) -> Option<String> {
    let prototype = Some(member).filter(|member| is_access(t.kind(*member))).and_then(|member| expression(t, member))?;
    let owner = Some(prototype).filter(|node| is_access(t.kind(*node))).and_then(|node| expression(t, node))?;
    let suffix = &t.node_text(prototype)[t.node_text(owner).len()..];
    (t.kind(owner) == K::IDENTIFIER && matches!(suffix, ".prototype" | "['prototype']" | "[\"prototype\"]")).then(|| own_text(t, owner))
}

/// The names of a class and of what it extends.
fn class_names(t: T, class: u32) -> Vec<String> {
    let parents = heritage_clauses(t, class).into_iter().flat_map(|(_, types)| types).filter_map(|kind| expression(t, kind));
    t.child(class, "name").into_iter().chain(parents).map(|name| own_text(t, name)).collect()
}

/// Whether the file has a form that is read differently on its own.
fn has_own_form(t: T) -> bool {
    (ROOT..t.count()).any(|node| match t.kind(node) {
        K::VARIABLE_DECLARATION => renames_this(t, node),
        K::BINARY_EXPRESSION => is_named_by_constant(t, node),
        _ => false,
    })
}

/// The first script with a class whose fields the compilers read differently. A member put on a prototype
/// counts for the classes of that name and those that extend it, in any script.
pub fn differing_script<'a>(scripts: &[(&'a String, Rc<NodeTable>)]) -> Option<&'a String> {
    let classes: HashSet<String> = scripts
        .iter()
        .flat_map(|(_, t)| (ROOT..t.count()).filter(|node| is_class_like(t.kind(*node))).flat_map(|class| class_names(t, class)))
        .collect();
    let adds = |t: T| (ROOT..t.count()).any(|node| extended_name(t, node).is_some_and(|name| classes.contains(&name)));
    scripts.iter().find(|(_, t)| has_own_form(t) || adds(t)).map(|(name, _)| *name)
}
