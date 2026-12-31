//! The answers about signatures that rules ask most, kept by the number of the call's node or of the signature.
use super::{KEPT_ANSWERS, Session};
use crate::typescript::types::kept_types::Kept;
use crate::typescript::types::nodes::parse_handle;
use crate::typescript::types::server::{Predicate, Signature, Type};
use rustc_hash::FxHashMap;
use std::rc::Rc;

#[derive(Default)]
pub struct Signatures {
    resolved: Kept<Signature>,
    /// By the type, and whether they are construct signatures.
    of_types: FxHashMap<(u64, bool), Rc<Vec<Signature>>>,
    returned: FxHashMap<u64, Option<Type>>,
    predicates: FxHashMap<u64, Option<Predicate>>,
}

impl Signatures {
    pub fn release(&mut self) {
        self.resolved.release_over(KEPT_ANSWERS);
        if self.of_types.len() > KEPT_ANSWERS {
            self.of_types.clear();
        }
        if self.returned.len() > KEPT_ANSWERS {
            self.returned.clear();
        }
        if self.predicates.len() > KEPT_ANSWERS {
            self.predicates.clear();
        }
    }
}

impl Session {
    /// `getResolvedSignature` of a call or `new` expression, by its handle.
    pub fn resolved_signature(&mut self, call: &str) -> Result<Option<Signature>, String> {
        let (node, _, path) = parse_handle(call).ok_or_else(|| format!("{call} names no node"))?;
        if let Some(known) = self.signatures.resolved.known(path, node) {
            return Ok(known);
        }
        let found = self.resolved_signatures(&[call])?.pop().flatten();
        self.signatures.resolved.keep(path, node, found.clone());
        Ok(found)
    }

    /// The same for many calls, not kept.
    pub fn resolved_signatures(&mut self, calls: &[&str]) -> Result<Vec<Option<Signature>>, String> {
        self.server.resolved_signatures(&self.project, calls)
    }

    /// `getContextualType` of many expressions by their handles, not kept.
    pub fn contextual_types(&mut self, places: &[&str]) -> Result<Vec<Option<Type>>, String> {
        self.server.contextual_types(&self.project, places)
    }

    /// `getSignaturesOfType`: the call signatures of a type or its construct ones.
    pub fn signatures_of(&mut self, kind: &Type, construct: bool) -> Result<Rc<Vec<Signature>>, String> {
        let key = (kind.id, construct);
        if let Some(known) = self.signatures.of_types.get(&key) {
            return Ok(Rc::clone(known));
        }
        let found = Rc::new(self.server.signatures_of(&self.project, kind.id, construct)?);
        self.signatures.of_types.insert(key, Rc::clone(&found));
        Ok(found)
    }

    /// `getReturnTypeOfSignature`.
    pub fn return_type(&mut self, signature: &Signature) -> Result<Option<Type>, String> {
        if let Some(known) = self.signatures.returned.get(&signature.id) {
            return Ok(known.clone());
        }
        let found = self.server.return_type(&self.project, signature.id)?;
        self.signatures.returned.insert(signature.id, found.clone());
        Ok(found)
    }

    /// `getTypePredicateOfSignature`.
    pub fn predicate(&mut self, signature: &Signature) -> Result<Option<Predicate>, String> {
        if let Some(known) = self.signatures.predicates.get(&signature.id) {
            return Ok(*known);
        }
        let found = self.server.predicate(&self.project, signature.id)?;
        self.signatures.predicates.insert(signature.id, found);
        Ok(found)
    }
}
