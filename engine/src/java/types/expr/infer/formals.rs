//! The parameter types of a call with its type variables filled.
use crate::java::fields::Fields;
use crate::java::types::expr::Call;
use crate::java::types::model::{Bindings, Type};
use crate::java::types::scope::{Resolver, enclosing_type};
use tree_sitter::Node;

impl Resolver<'_> {
    /// The method or constructor that a call, a creation, a delegation or an enum constant runs.
    pub(in crate::java::types::expr) fn resolve_any(&self, call: Node) -> Option<Call> {
        match call.kind() {
            "method_invocation" => self.resolve_call(call),
            "object_creation_expression" => self.resolve_constructor(call),
            "explicit_constructor_invocation" => self.resolve_delegation(call),
            "enum_constant" => {
                let owner = self.own_type(&enclosing_type(self.file, self.scope, call)?);
                let info = self.index.get(&owner.name())?;
                let constructors = info.methods.iter().filter(|method| method.name == "<init>");
                let candidates = constructors.map(|method| (info, method)).collect::<Vec<_>>();
                self.select(owner, &candidates, &self.shapes(call))
            }
            _ => None,
        }
    }

    /// The method or constructor behind a call, with the formal parameter types as they stand at this call:
    /// type variables replaced by what the receiver and the arguments make of them, then erased.
    pub fn call_formals(&self, call: Node) -> Option<(Call, Vec<Type>)> {
        if self.depth.get() == 0 {
            self.work.set(0);
        }
        let mut resolved = self.resolve_any(call)?;
        if call.kind() == "object_creation_expression"
            && let Some(created) = self.created_type(call)
        {
            resolved.receiver = created;
        }
        let method = &resolved.method;
        if resolved.raw {
            let formals = method.parameters.clone();
            return Some((resolved, formals));
        }
        let mut map = self.call_map(&resolved, call, true);
        if call.kind() == "method_invocation"
            && !method.type_parameters.is_empty()
            && call.field("type_arguments").is_none()
            && let Some(wanted) = self.target(call, true).filter(|wanted| !wanted.open())
        {
            self.fill_from_context(&resolved, &wanted, &mut map);
        }
        let pairs = method.generic_parameters.iter().zip(&method.parameters);
        let formals = pairs
            .map(|(generic, erased)| {
                let fitted = generic.substitute(&map);
                if fitted.open() { erased.clone() } else { fitted.erased() }
            })
            .collect();
        Some((resolved, formals))
    }

    /// A type the context asks for decides a type variable ahead of the arguments:
    /// `Map<String, Object> m = Map.of("a", 1)`.
    fn fill_from_context(&self, resolved: &Call, wanted: &Type, map: &mut Bindings) {
        let method = &resolved.method;
        let mut own = self.member_map(&resolved.receiver, &resolved.declaring);
        own.retain(|name, _| !method.type_parameters.contains(name));
        let made = method.generic_returns.substitute(&own);
        let mut wider = Bindings::default();
        self.unify(&made, wanted, &method.type_parameters, &mut wider);
        // A returned bare type variable (or an array of one) only gets an upper bound from the context: javac
        // keeps the type the arguments give it, as in `Object o = into(builder)`.
        let mut element = &method.generic_returns;
        while let Type::Array(inner) = element {
            element = inner;
        }
        if matches!(element, Type::Variable(_)) {
            wider.retain(|name, _| !map.contains_key(name));
        }
        for (name, kind) in wider {
            let is_narrower = map.get(&name).is_none_or(|known| self.assignable(known, &kind, true));
            if is_narrower && !kind.mentions_variable() && !matches!(kind, Type::Wildcard) {
                map.insert(name, kind);
            }
        }
    }
}
