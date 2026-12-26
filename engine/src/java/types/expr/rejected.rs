//! Calls javac rejects: no method of the name is applicable, or no applicable one is more specific than the others.
//! The answer is `true` only where every class involved is known up to its roots and every argument has a known type.
use super::{Receiver, Resolver, Shape};
use crate::engine::source::children;
use crate::java::types::model::{ClassInfo, Method, OBJECT, Type};
use crate::java::types::scope::enclosing_types;
use tree_sitter::Node;

/// Classes a boxed value converts to or not depending on its primitive type, which the lenient applicability test does
/// not tell apart.
const UNEVEN_BOX_TARGETS: [&str; 5] = [
    "java.lang.Number",
    "java.lang.Comparable",
    "java.io.Serializable",
    "java.lang.constant.Constable",
    "java.lang.constant.ConstantDesc",
];

impl Resolver<'_> {
    /// Whether javac reports an error for the call: no applicable method, or an ambiguous choice.
    pub fn rejected(&self, call: Node) -> bool {
        let Some(name) = call.child_by_field_name("name").map(|name| self.file.text_of(name)) else {
            return false;
        };
        let shapes = self.shapes(call);
        if !shapes
            .iter()
            .all(|shape| matches!(shape, Shape::Typed(kind) if self.decided_type(kind)))
        {
            return false;
        }
        let Some(owner) = self.rejecting_owner(call, name) else {
            return false;
        };
        let candidates = self.index.methods(&owner.name(), name);
        let formals: Vec<Vec<Type>> = candidates
            .iter()
            .map(|(class, method)| self.formals(&owner, class, method))
            .collect();
        let primitive = shapes
            .iter()
            .any(|shape| matches!(shape, Shape::Typed(Type::Primitive(_))));
        let unlisted = formals
            .iter()
            .flatten()
            .any(|formal| matches!(formal, Type::Class(name, _) if UNEVEN_BOX_TARGETS.contains(&name.as_str())));
        if primitive && unlisted {
            return false;
        }
        for phase in 0..3 {
            let applicable: Vec<usize> = (0..candidates.len())
                .filter(|at| self.applicable(candidates[*at].1, &formals[*at], &shapes, phase))
                .collect();
            match applicable.as_slice() {
                [] => {}
                [_] => return false,
                several => return phase < 2 && self.ambiguous(&candidates, &formals, several),
            }
        }
        true
    }

    /// A type the applicability test decides exactly for: every class in it known up to its roots.
    fn decided_type(&self, kind: &Type) -> bool {
        match kind {
            Type::Primitive(_) | Type::Null => true,
            Type::Class(name, _) => name != "?" && self.index.has(name) && self.index.complete(name),
            Type::Array(element) => self.decided_type(element),
            _ => false,
        }
    }

    /// A formal parameter type the test decides exactly for: raw, or with unbounded wildcards only, so that erased
    /// subtyping is subtyping.
    fn plain_formal(&self, kind: &Type) -> bool {
        match kind {
            Type::Primitive(_) => true,
            Type::Class(..) => {
                self.decided_type(kind)
                    && matches!(
                        kind,
                        Type::Class(_, arguments) if arguments.iter().all(|argument| *argument == Type::Wildcard)
                    )
            }
            Type::Array(element) => self.plain_formal(element),
            _ => false,
        }
    }

    fn formals(&self, owner: &Type, class: &ClassInfo, method: &Method) -> Vec<Type> {
        let map = self.index.member_map(owner, &class.name);
        let fitted = method.generic_parameters.iter().zip(&method.parameters);
        fitted
            .map(|(generic, erased)| {
                if method.type_parameters.is_empty() {
                    generic.substitute(&map)
                } else {
                    erased.clone()
                }
            })
            .collect()
    }

    /// The class javac looks the method up in, where it is sure to look there and the class is known to its roots.
    fn rejecting_owner(&self, call: Node, name: &str) -> Option<Type> {
        if children(call).iter().any(|part| part.kind() == "super") {
            return None;
        }
        let owner = match call.child_by_field_name("object") {
            Some(object) => match self.receiver(object)? {
                Receiver::Static(owner) => Type::class(&owner),
                Receiver::Value(owner @ Type::Class(..)) => owner,
                Receiver::Value(_) => return None,
            },
            None => self.unqualified_owner(call, name)?,
        };
        let info = self.index.get(&owner.name())?;
        if self.hidden_by_access(call, &info.name, name) {
            return None;
        }
        let object_member = info.is_interface && !self.index.methods(OBJECT, name).is_empty();
        (self.index.complete(&info.name) && !object_member).then_some(owner)
    }

    /// The innermost enclosing class with a method of the name, else the one class a single static import names.
    fn unqualified_owner(&self, call: Node, name: &str) -> Option<Type> {
        for owner in enclosing_types(self.scope, call) {
            if !self.index.has(&owner) || !self.index.complete(&owner) {
                return None;
            }
            if self.hidden_by_access(call, &owner, name) {
                return None;
            }
            if !self.index.methods(&owner, name).is_empty() {
                return Some(self.own_type(&owner));
            }
        }
        match self.scope.static_single.get(name).map(Vec::as_slice) {
            Some([only]) => return Some(Type::class(&self.class_name(call, only).unwrap_or(only.clone()))),
            Some(_) => return None,
            None => {}
        }
        let demanded = &self.scope.static_on_demand;
        if !demanded
            .iter()
            .all(|owner| self.index.has(owner) && self.index.complete(owner))
        {
            return None;
        }
        match demanded
            .iter()
            .filter(|owner| !self.index.methods(owner, name).is_empty())
            .collect::<Vec<_>>()
            .as_slice()
        {
            [only] => Some(Type::class(only)),
            _ => None,
        }
    }

    /// A method of the name that may not be a member where the call is: package-private in another package, or private
    /// in a class the call is not inside.
    fn hidden_by_access(&self, call: Node, owner: &str, name: &str) -> bool {
        let around = enclosing_types(self.scope, call);
        let private_elsewhere = |class: &ClassInfo, method: &Method| method.is_private && !around.contains(&class.name);
        self.index.methods(owner, name).iter().any(|(class, method)| {
            (method.package_private && class.package != self.scope.package) || private_elsewhere(class, method)
        })
    }

    /// Whether a call names a static method, where every method of the name it can mean agrees.
    pub fn calls_static(&self, call: Node) -> Option<bool> {
        let name = self.file.text_of(call.child_by_field_name("name")?);
        let owner = self.rejecting_owner(call, name)?;
        let candidates = self.index.methods(&owner.name(), name);
        let qualified_by_class = call
            .child_by_field_name("object")
            .is_some_and(|object| matches!(self.receiver(object), Some(Receiver::Static(_))));
        let first = candidates.first()?.1.is_static;
        (qualified_by_class || candidates.iter().all(|(_, method)| method.is_static == first))
            .then_some(first || qualified_by_class)
    }

    /// No applicable candidate is more specific than all the others. Decided only for accessible, non-generic methods
    /// with plain parameter types, where applicability and subtyping are exact.
    fn ambiguous(&self, candidates: &[(&ClassInfo, &Method)], formals: &[Vec<Type>], applicable: &[usize]) -> bool {
        let decidable = applicable.iter().all(|at| {
            let (class, method) = candidates[*at];
            let open =
                method.detail.access & 1 != 0 || (class.package == self.scope.package && method.detail.access & 6 == 0);
            open && !method.is_private
                && method.type_parameters.is_empty()
                && formals[*at].iter().all(|formal| self.plain_formal(formal))
        });
        let narrower = |first: &[Type], second: &[Type]| {
            first
                .iter()
                .zip(second)
                .all(|(a, b)| a == b || self.assignable(a, b, true))
        };
        decidable
            && !applicable
                .iter()
                .any(|at| applicable.iter().all(|other| narrower(&formals[*at], &formals[*other])))
    }
}
