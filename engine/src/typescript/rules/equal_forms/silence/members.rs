//! Property reads and parameters that run no code and find an object where they expect one.
use super::Reader;
use crate::typescript::rules::equal_forms::conditions::is_plain_object;
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::view::Node;
use crate::typescript::types::server::Type;
use crate::typescript::types::tables::{symbol_flags, type_flags};

const MISSING: u32 = type_flags::UNDEFINED | type_flags::NULL | type_flags::VOID;
const OPEN: u32 = type_flags::ANY | type_flags::UNKNOWN | type_flags::NEVER;

/// `a[b]`, whose type leaves out that the element can be missing, an assertion, or a call of a plain function, which
/// can hand either of them on.
fn hides_missing(node: Node) -> bool {
    match node.kind() {
        "MemberExpression" => node.flag("computed"),
        "CallExpression" => node.node("callee").is_some_and(|callee| callee.is("Identifier")),
        kind => matches!(kind, "TSNonNullExpression" | "TSAsExpression" | "TSTypeAssertion"),
    }
}

fn is_optional_chain(node: Node) -> bool {
    std::iter::successors(Some(node), |current| current.node("object").or_else(|| current.node("callee")))
        .any(|link| link.flag("optional"))
}

impl<'a> Reader<'a> {
    /// The types of the object a property is read from, unless one of them is unknown or can be missing.
    pub(super) fn owners(&self, object: Node<'a>, optional: bool) -> Option<Vec<Type>> {
        let mut types = self.facts.types.borrow_mut();
        let mut kind = types.type_at(object.start(), object.end())?;
        if optional || self.may_throw {
            kind = types.non_nullable(&kind)?;
        }
        let kinds = if kind.flags & type_flags::UNION == 0 { vec![kind] } else { types.parts(&kind).to_vec() };
        (!kinds.is_empty() && kinds.iter().all(|kind| kind.flags & (MISSING | OPEN) == 0)).then_some(kinds)
    }

    /// Whether the type of an object hides that it can be missing: an element read, what a function of the file gives
    /// back, or a name that was given such a value.
    pub(super) fn can_be_missing(&self, object: Node<'a>) -> bool {
        if hides_missing(object) {
            return true;
        }
        let Some(symbol) = variable_of(self.facts.scopes, object).filter(|_| object.is("Identifier")) else {
            return false;
        };
        let started = self.facts.scopes.defs(symbol).iter().any(|definition| {
            let picked =
                definition.name.parent().is_some_and(|parent| parent.is("ArrayPattern") || parent.flag("computed"));
            picked || definition.node.node("init").is_some_and(hides_missing)
        });
        started
            || self.facts.scopes.references(symbol).iter().filter(|reference| reference.write).any(|reference| {
                let assignment = reference.identifier.parent().filter(|parent| parent.is("AssignmentExpression"));
                assignment.and_then(|assignment| assignment.node("right")).is_some_and(hides_missing)
            })
    }

    /// Whether the object of a member read or a method call is worked out silently and is there.
    pub(super) fn is_present(&self, member: Node<'a>, object: Node<'a>) -> bool {
        let optional = member.flag("optional");
        self.reads(object)
            && (optional || self.may_throw || !(self.can_be_missing(object) || is_optional_chain(object)))
    }

    /// A declared property without a getter.
    fn is_field(&self, owner: &Type, name: &str) -> bool {
        let mut types = self.facts.types.borrow_mut();
        let Some(owner) = types.apparent(owner) else { return false };
        types.property(&owner, name).is_some_and(|property| property.flags & symbol_flags::ACCESSOR == 0)
    }

    fn reads_element(&self, object: Node<'a>, key: Node<'a>, owners: &[Type]) -> bool {
        let is_list = |kind: &Type| kind.is_tuple || self.facts.types.borrow_mut().is_array_type(kind);
        let plain_key = self.reads(key) && (self.is_number(key) || self.is_text(key));
        plain_key && (owners.iter().all(is_list) || is_plain_object(self.facts, object))
    }

    pub(super) fn reads_member(&self, member: Node<'a>) -> bool {
        let (Some(object), Some(property)) = (member.node("object"), member.node("property")) else { return false };
        if !self.is_present(member, object) {
            return false;
        }
        let Some(owners) = self.owners(object, member.flag("optional")) else { return false };
        if member.flag("computed") {
            return self.reads_element(object, property, &owners);
        }
        property.is("Identifier")
            && property.name().is_some_and(|name| owners.iter().all(|owner| self.is_field(owner, &name)))
    }

    /// A parameter that is a name, or takes named fields out of an object without defaults.
    pub(super) fn takes(&self, parameter: Node<'a>) -> bool {
        if parameter.is("Identifier") {
            return true;
        }
        if !parameter.is("ObjectPattern") {
            return false;
        }
        let Some(owners) = self.owners(parameter, false) else { return false };
        parameter.nodes("properties").into_iter().all(|property| {
            let plain = property.is("Property")
                && !property.flag("computed")
                && property.node("value").is_some_and(|value| value.is("Identifier"));
            let name = property.node("key").filter(|_| plain).and_then(|key| key.name());
            name.is_some_and(|name| owners.iter().all(|owner| self.is_field(owner, &name)))
        })
    }
}
