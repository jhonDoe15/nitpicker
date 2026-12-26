//! What the Spring on the class path does with `@Transactional`, where versions differ.
use crate::behaviours::{self, Answer};
use crate::java::effects::classes::index::ClassIndex;
use std::cell::RefCell;
use std::collections::HashMap;

const ANNOTATION: &str = "org/springframework/transaction/annotation/Transactional";
/// The class of Spring that reads the annotation of JTA; the parameter of its method names the one it reads.
const JTA: &str = "org/springframework/transaction/annotation/JtaTransactionAnnotationParser";
const NON_PUBLIC: &str = "spring-tx/transactional-on-non-public-methods";

pub struct Library {
    /// Whether a method that is not public can have a transaction.
    pub non_public: Answer,
    jta: Option<Vec<String>>,
    /// The classes looked at, and whether an annotation of theirs is about transactions.
    pub written: RefCell<HashMap<String, bool>>,
    /// The same with everything a class extends and implements.
    pub involved: RefCell<HashMap<String, bool>>,
}

impl Library {
    pub fn of(index: &ClassIndex) -> Library {
        let manifest = index.manifest(ANNOTATION);
        let non_public = manifest.map_or(Answer::Unknown, |text| behaviours::by_manifest(NON_PUBLIC, &text));
        let parser = index.library(JTA);
        let class = parser.as_ref().and_then(|header| header.class());
        let jta = class.map(|class| class.methods.iter().map(|method| method.desc.to_string()).collect());
        Library {
            non_public,
            jta,
            written: RefCell::default(),
            involved: RefCell::default(),
        }
    }

    /// Whether Spring reads this `@Transactional`: its own always, that of JTA in the package it was built for.
    pub fn reads(&self, desc: &str) -> Answer {
        if desc.contains("springframework") {
            return Answer::Holds;
        }
        match &self.jta {
            Some(methods) if methods.iter().any(|method| method.starts_with(&format!("({desc})"))) => Answer::Holds,
            Some(_) => Answer::Differs,
            None => Answer::Unknown,
        }
    }
}
