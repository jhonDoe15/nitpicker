//! Members a JavaScript file gives a class outside the usual `this.total = 0` of a constructor, in the few
//! forms the Node check and TypeScript 7 read differently. The Node check judges a project that has one.
use super::syntax::{
    T, accessed_name, enclosing_closure, expression, heritage_clauses, is_access, is_class_like, is_named,
    is_plain_assignment, own_text, this_owner, unwrap,
};
use super::{At, Cx, Found};
use crate::typescript::types::nodes::ROOT;
use crate::typescript::types::tables::{kind as K, type_flags};
use std::collections::HashSet;

fn enclosing_class(t: T, node: u32) -> Option<u32> {
    std::iter::successors(t.parent(node), |above| t.parent(*above)).find(|above| is_class_like(t.kind(*above)))
}

/// The member an assignment writes: `this.total` in `this.total = 0`.
fn written_member(t: T, assignment: u32) -> Option<u32> {
    t.child(assignment, "left")
        .filter(|member| is_plain_assignment(t, *member) && is_access(t.kind(*member)))
}

/// The class an assignment such as `this.total = 0` stands in, with the member it writes.
pub fn field_of_class(t: T, assignment: u32) -> Option<(u32, u32)> {
    let member = written_member(t, assignment)
        .filter(|member| expression(t, *member).is_some_and(|object| t.kind(object) == K::THIS_KEYWORD))?;
    Some((enclosing_class(t, assignment)?, member))
}

/// `const self = this; self.total = 0`: a field of the class or function in the Node check only.
fn renames_this(t: T, declaration: u32) -> bool {
    let is_this = t
        .child(declaration, "initializer")
        .is_some_and(|value| t.kind(unwrap(t, value)) == K::THIS_KEYWORD);
    let name = t.child(declaration, "name").filter(|_| is_this);
    let (Some(name), Some(place)) = (name.map(|name| own_text(t, name)), enclosing_closure(t, declaration)) else {
        return false;
    };
    let writes = |node: u32| {
        written_member(t, node)
            .and_then(|member| expression(t, member))
            .is_some_and(|object| is_named(t, object, &name))
    };
    (declaration..t.count())
        .take_while(|node| t.pos(*node) < t.end(place))
        .any(|node| writes(node) && enclosing_closure(t, node) == Some(place))
}

/// `this[KEY] = 0` where the compiler knows the one key: the compilers name the field differently.
fn has_known_key(cx: &mut Cx, t: T, file: u32, member: u32) -> Found<bool> {
    let key = t.child(member, "argumentExpression").filter(|key| {
        matches!(
            t.kind(*key),
            K::IDENTIFIER | K::PROPERTY_ACCESS_EXPRESSION | K::ELEMENT_ACCESS_EXPRESSION
        )
    });
    let Some(key) = key else { return Ok(false) };
    let known = type_flags::STRING_OR_NUMBER_LITERAL_OR_UNIQUE | type_flags::ENUM_LITERAL;
    Ok(cx
        .type_at(At { file, node: key })?
        .is_some_and(|kind| kind.flags & known != 0))
}

/// `Cart.prototype.total = 0` or `Cart.prototype = {}`.
fn writes_prototype(t: T, assignment: u32) -> bool {
    let is_prototype = |node: u32| accessed_name(t, node).as_deref() == Some("prototype");
    written_member(t, assignment).is_some_and(|member| {
        is_prototype(member) || expression(t, member).is_some_and(|object| is_prototype(unwrap(t, object)))
    })
}

/// `function Cart() { this.total = 0; }`: TypeScript 7 does not know what `new Cart()` makes.
fn fills_function(t: T, assignment: u32) -> bool {
    let is_this = |member: &u32| expression(t, *member).is_some_and(|object| t.kind(object) == K::THIS_KEYWORD);
    let owner = written_member(t, assignment)
        .filter(is_this)
        .and_then(|member| this_owner(t, member));
    owner.is_some_and(|owner| match t.kind(owner) {
        K::FUNCTION_DECLARATION => true,
        K::FUNCTION_EXPRESSION => t
            .parent(owner)
            .is_none_or(|holder| t.kind(holder) != K::CALL_EXPRESSION || expression(t, holder) == Some(owner)),
        _ => false,
    })
}

fn is_in_constructor(t: T, node: u32) -> bool {
    this_owner(t, node).is_some_and(|owner| t.kind(owner) == K::CONSTRUCTOR)
}

/// The assignments of a class to its members, with the member's name.
fn assigned_members(t: T, class: u32) -> Vec<(u32, String)> {
    let inside = (class..t.count()).take_while(|node| t.pos(*node) < t.end(class));
    let written = inside.filter_map(|node| {
        let (owner, member) = field_of_class(t, node)?;
        accessed_name(t, member)
            .filter(|_| owner == class)
            .map(|name| (node, name))
    });
    written.collect()
}

/// `load(() => { this.cart = new Cart(); })` in a constructor and `this.cart = undefined` in a method: only the
/// JavaScript compiler takes the type from the constructor.
fn assigns_later(t: T, class: u32) -> bool {
    let assigned = assigned_members(t, class);
    let is_later = |node: u32| is_in_constructor(t, node) && enclosing_closure(t, node) != this_owner(t, node);
    let elsewhere = |name: &str| {
        assigned
            .iter()
            .any(|(node, each)| each == name && !is_in_constructor(t, *node))
    };
    assigned.iter().any(|(node, name)| is_later(*node) && elsewhere(name))
}

/// A method that assigns a field the class inherits: a field of its own in TypeScript 7 only.
fn assigns_inherited(cx: &mut Cx, t: T, file: u32, class: u32) -> Found<bool> {
    let assigned = assigned_members(t, class);
    let own: HashSet<String> = t
        .listed(class, "members")
        .into_iter()
        .filter_map(|member| t.child(member, "name"))
        .map(|name| own_text(t, name))
        .collect();
    if assigned.is_empty() {
        return Ok(false);
    }
    for clause in heritage_clauses(t, class)
        .into_iter()
        .filter(|(implements, _)| !implements)
        .flat_map(|(_, types)| types)
    {
        let Some(kind) = cx.type_at(At { file, node: clause })? else {
            continue;
        };
        for (_, name) in assigned
            .iter()
            .filter(|(node, name)| !own.contains(name) && !is_in_constructor(t, *node))
        {
            if cx.has_property(&kind, name)? {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// `this.total = void 0`, which declares no field in the JavaScript compiler.
fn assigns_nothing(t: T, assignment: u32) -> bool {
    t.child(assignment, "right")
        .is_some_and(|value| t.kind(value) == K::VOID_EXPRESSION)
}

/// `/** @type {number} */ this.total;`, a member that TypeScript 7 sometimes leaves out.
fn only_names_field(t: T, tag: u32) -> bool {
    let statement = t
        .parent(tag)
        .and_then(|comment| t.parent(comment))
        .filter(|host| t.kind(*host) == K::EXPRESSION_STATEMENT);
    statement
        .and_then(|statement| expression(t, statement))
        .is_some_and(|member| is_access(t.kind(member)))
}

/// Whether the compilers read a class, or a constructor function, of the script differently.
pub fn differ(cx: &mut Cx, t: T, file: u32) -> Found<bool> {
    for node in ROOT..t.count() {
        let differs = match t.kind(node) {
            K::VARIABLE_DECLARATION => renames_this(t, node),
            K::JS_DOC_TYPE_TAG => only_names_field(t, node),
            K::BINARY_EXPRESSION if writes_prototype(t, node) || fills_function(t, node) => true,
            K::BINARY_EXPRESSION => match field_of_class(t, node) {
                Some((_, member)) => assigns_nothing(t, node) || has_known_key(cx, t, file, member)?,
                None => false,
            },
            kind if is_class_like(kind) => assigns_later(t, node) || assigns_inherited(cx, t, file, node)?,
            _ => false,
        };
        if differs {
            return Ok(true);
        }
    }
    Ok(false)
}
