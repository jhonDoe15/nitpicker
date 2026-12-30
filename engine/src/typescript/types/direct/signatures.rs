//! The questions about signatures, contextual types and properties, which rules ask most, as typed calls.
use super::{Direct, Made};
use crate::typescript::types::server::{self, Predicate};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use tsrs_checker::{Checker, ContextFlags, Signature, SignatureKind, Type};
use tsrs_core::P;

impl Direct {
    fn checked<T>(&mut self, ask: impl FnOnce(&mut Direct, &mut Checker) -> Result<T, String>) -> Result<T, String> {
        let mut checker = self.program.get_type_checker(&self.context);
        let answered = catch_unwind(AssertUnwindSafe(|| ask(self, &mut checker)));
        answered.unwrap_or_else(|panic| Err(super::panicked(&*panic)))
    }

    fn known_type(&self, id: u64) -> Result<P<Type>, String> {
        let known = self.types.get(&id).copied();
        known.ok_or_else(|| format!("type {id} was never named in an answer"))
    }

    fn known_signature(&self, id: u64) -> Result<P<Signature>, String> {
        let known = self.signatures.get(&id).map(|(signature, _)| *signature);
        known.ok_or_else(|| format!("signature {id} was never named in an answer"))
    }

    /// `getResolvedSignature` of calls by their handles.
    pub fn resolved_signatures(&mut self, calls: &[&str]) -> Result<Vec<Option<server::Signature>>, String> {
        self.checked(|direct, checker| {
            let resolved = calls.iter().map(|call| {
                let node = direct.node(call)?;
                direct
                    .signature(checker.get_resolved_signature_exported(node))
                    .map(Some)
            });
            resolved.collect()
        })
    }

    /// `getContextualType` of expressions by their handles.
    pub fn contextual_types(&mut self, places: &[&str]) -> Result<Vec<Option<server::Type>>, String> {
        self.checked(|direct, checker| {
            let types = places.iter().map(|place| {
                let node = direct.node(place)?;
                let kind = checker.get_contextual_type_exported(node, ContextFlags::None);
                kind.map(|kind| direct.kind(checker, kind)).transpose()
            });
            types.collect()
        })
    }

    /// `getSignaturesOfType`: the call signatures or the construct ones.
    pub fn signatures_of(&mut self, kind: u64, construct: bool) -> Result<Vec<server::Signature>, String> {
        self.checked(|direct, checker| {
            let asked = if construct {
                SignatureKind::Construct
            } else {
                SignatureKind::Call
            };
            let signatures = checker.get_signatures_of_type_exported(direct.known_type(kind)?, asked);
            signatures
                .iter()
                .map(|signature| direct.signature(*signature))
                .collect()
        })
    }

    /// `getReturnTypeOfSignature`.
    pub fn return_type(&mut self, signature: u64) -> Result<Option<server::Type>, String> {
        self.checked(|direct, checker| {
            let returned = checker.get_return_type_of_signature_exported(direct.known_signature(signature)?);
            direct.kind(checker, returned).map(Some)
        })
    }

    /// `getTypePredicateOfSignature`.
    pub fn predicate(&mut self, signature: u64) -> Result<Option<Predicate>, String> {
        self.checked(|direct, checker| {
            let signature = direct.known_signature(signature)?;
            let predicate = checker.get_type_predicate_of_signature_exported(signature);
            Ok(predicate.map(|predicate| Predicate {
                kind: predicate.kind() as u32,
                parameter_index: Some(predicate.parameter_index().map_or(-1, |index| index as i64)),
                has_type: predicate.type_().is_some(),
            }))
        })
    }

    /// `getPropertyOfType`.
    pub fn property(&mut self, kind: u64, name: &str, made: &mut Made) -> Result<Option<Rc<server::Symbol>>, String> {
        self.checked(|direct, checker| {
            let property = checker.get_property_of_type_exported(direct.known_type(kind)?, name);
            property.map(|property| direct.made_symbol(property, made)).transpose()
        })
    }

    /// `getSymbolOfType`.
    pub fn type_symbol(&mut self, kind: u64, made: &mut Made) -> Result<Option<Rc<server::Symbol>>, String> {
        let symbol = self.known_type(kind)?.symbol();
        symbol.map(|symbol| self.made_symbol(symbol, made)).transpose()
    }
}
