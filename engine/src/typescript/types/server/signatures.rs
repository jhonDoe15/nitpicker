//! The questions rules ask most, as typed calls to the linked compiler and as requests to any other one.
use super::{Predicate, Project, Server, Signature, Symbol, Type};
use crate::typescript::types::direct::{Answer, Made};
use serde_json::json;
use std::rc::Rc;

impl Server {
    /// `getResolvedSignature` of calls by their handles.
    pub fn resolved_signatures(&mut self, project: &Project, calls: &[&str]) -> Result<Vec<Option<Signature>>, String> {
        let method = "getResolvedSignature";
        if let Some(found) = self.directly_answered(method, calls.len(), |direct| direct.resolved_signatures(calls)) {
            return found;
        }
        self.located(project, method, calls)
    }

    /// `getContextualType` of expressions by their handles.
    pub fn contextual_types(&mut self, project: &Project, places: &[&str]) -> Result<Vec<Option<Type>>, String> {
        let method = "getContextualType";
        if let Some(found) = self.directly_answered(method, places.len(), |direct| direct.contextual_types(places)) {
            return found;
        }
        self.located(project, method, places)
    }

    fn located<T: Answer>(&mut self, project: &Project, method: &str, places: &[&str]) -> Result<Vec<T>, String> {
        let questions = places.iter().map(|place| json!({ "location": place })).collect();
        self.answer_many(project, method, questions)
    }

    /// `getSignaturesOfType`: the call signatures or the construct ones.
    pub fn signatures_of(&mut self, project: &Project, kind: u64, construct: bool) -> Result<Vec<Signature>, String> {
        let method = "getSignaturesOfType";
        if let Some(found) = self.directly_answered(method, 1, |direct| direct.signatures_of(kind, construct)) {
            return found;
        }
        let question = json!({ "type": kind, "kind": u8::from(construct) });
        let found: Option<Vec<Signature>> = self.answer(project, method, question)?;
        Ok(found.unwrap_or_default())
    }

    /// `getReturnTypeOfSignature`.
    pub fn return_type(&mut self, project: &Project, signature: u64) -> Result<Option<Type>, String> {
        let method = "getReturnTypeOfSignature";
        if let Some(found) = self.directly_answered(method, 1, |direct| direct.return_type(signature)) {
            return found;
        }
        self.answer(project, method, json!({ "objectId": signature }))
    }

    /// `getTypePredicateOfSignature`.
    pub fn predicate(&mut self, project: &Project, signature: u64) -> Result<Option<Predicate>, String> {
        let method = "getTypePredicateOfSignature";
        if let Some(found) = self.directly_answered(method, 1, |direct| direct.predicate(signature)) {
            return found;
        }
        self.answer(project, method, json!({ "signature": signature }))
    }

    /// `getPropertyOfType`.
    pub fn property_of(
        &mut self,
        project: &Project,
        kind: u64,
        name: &str,
        made: &mut Made,
    ) -> Result<Option<Rc<Symbol>>, String> {
        let method = "getPropertyOfType";
        if let Some(found) = self.directly_answered(method, 1, |direct| direct.property(kind, name, made)) {
            return found;
        }
        let found: Option<Symbol> = self.answer(project, method, json!({ "type": kind, "name": name }))?;
        Ok(found.map(Rc::new))
    }

    /// `getSymbolOfType`.
    pub fn symbol_of_type(
        &mut self,
        project: &Project,
        kind: &Type,
        made: &mut Made,
    ) -> Result<Option<Rc<Symbol>>, String> {
        let method = "getSymbolOfType";
        if kind.symbol.is_none() {
            return Ok(None);
        }
        if let Some(found) = self.directly_answered(method, 1, |direct| direct.type_symbol(kind.id, made)) {
            return found;
        }
        let found: Option<Symbol> = self.answer(project, method, json!({ "objectId": kind.id }))?;
        Ok(found.map(Rc::new))
    }
}
