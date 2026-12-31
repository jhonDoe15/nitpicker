//! PMD's `TypeOps.findFunctionalInterfaceMethod`: whether an interface leaves one method open.
use crate::java::pmd::coded::beans::types::normal;
use crate::java::types::index::TypeIndex;
use crate::java::types::model::{Bindings, ClassInfo, Method, OBJECT, Type, flag};

/// A method of an interface as a type that extends the interface has it.
struct Inherited<'i> {
    owner: &'i ClassInfo,
    method: &'i Method,
    /// The parameter types with the type arguments of the interface filled in, and the type variables of the method
    /// named by their places.
    parameters: Vec<Type>,
    /// The parameter types without type arguments.
    erased: Vec<Type>,
}

impl Inherited<'_> {
    /// Whether this method overrides the other where both are inherited: it has the same signature, or the one the
    /// other has without type arguments.
    fn can_override(&self, other: &Inherited) -> bool {
        self.method.name == other.method.name
            && self.parameters.len() == other.parameters.len()
            && (self.has_parameters_of(other) || self.parameters == other.erased)
    }

    fn has_parameters_of(&self, other: &Inherited) -> bool {
        let (own, others) = (&self.method.type_bounds, &other.method.type_bounds);
        let mut bounds = own.iter().zip(others);
        self.parameters == other.parameters
            && own.len() == others.len()
            && bounds.all(|(own, bound)| own == bound || self.may_bound(own) || other.may_bound(bound))
    }

    /// Whether the bound of a type variable may be a type variable of the interface, of which only the erasure is kept.
    fn may_bound(&self, bound: &Type) -> bool {
        self.owner.type_parameters.iter().any(|(_, erased)| erased == bound)
    }

    /// Whether every object has such a method, so that an interface cannot ask for it.
    fn is_of_every_object(&self) -> bool {
        match (self.method.name.as_str(), &self.method.parameters[..]) {
            ("hashCode" | "toString", []) => true,
            ("equals", [other]) => other.name() == OBJECT,
            _ => false,
        }
    }
}

fn erasure(shown: &Type, declared: &Type) -> Type {
    match shown {
        Type::Class(..) => shown.erased(),
        Type::Array(element) if !element.mentions_variable() => shown.erased(),
        _ => declared.clone(),
    }
}

fn as_inherited<'i>(owner: &'i ClassInfo, method: &'i Method, map: Option<&Bindings>) -> Inherited<'i> {
    let own = method.type_parameters.iter().enumerate();
    let places: Bindings = own
        .map(|(at, name)| (name.clone(), Type::Variable(format!("#{at}"))))
        .collect();
    let bounded = owner.bounded_formals(&method.name, &method.parameters);
    let written = bounded.unwrap_or(&method.generic_parameters).iter();
    let parameters: Vec<Type> = match map {
        Some(map) => written
            .map(|kind| normal(kind.substitute(&places).substitute(map)))
            .collect(),
        None => method.parameters.clone(),
    };
    let pairs = parameters.iter().zip(&method.parameters);
    Inherited {
        owner,
        method,
        erased: pairs.map(|(shown, declared)| erasure(shown, declared)).collect(),
        parameters,
    }
}

fn inherited<'i>(index: &'i TypeIndex, interface: &str) -> Vec<Inherited<'i>> {
    let variables = index
        .get(interface)
        .map_or_default(|info| info.type_parameters.as_slice());
    let own = variables.iter().map(|(name, _)| Type::Variable(name.clone())).collect();
    let receiver = Type::Class(interface.to_string(), own);
    let mut found = Vec::new();
    for ancestor in index.lineage(interface).iter() {
        let Some(info) = index.get(ancestor).filter(|info| info.is_interface) else {
            continue;
        };
        let map = index.interface_map(&receiver, ancestor);
        let is_raw = map.is_empty() && !info.type_parameters.is_empty();
        let methods = info.methods.iter().filter(|method| method.flags & flag::STATIC == 0);
        found.extend(methods.map(|method| as_inherited(info, method, (!is_raw).then_some(&map))));
    }
    found
}

pub fn is_functional(index: &TypeIndex, interface: &str) -> bool {
    let methods = inherited(index, interface);
    let is_overridden = |method: &Inherited| {
        methods.iter().any(|other| {
            other.owner.name != method.owner.name
                && other.can_override(method)
                && index.is_subtype(&other.owner.name, &method.owner.name)
        })
    };
    let open: Vec<&Inherited> = methods
        .iter()
        .filter(|method| method.method.is_abstract && !method.is_of_every_object() && !is_overridden(method))
        .collect();
    open.iter().any(|one| open.iter().all(|other| one.can_override(other)))
}
