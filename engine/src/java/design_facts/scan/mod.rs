//! `scan/`: what a method body does, read by one walk in javac's order.
mod decisions;
mod flow;
mod mutations;
mod usage;
mod walk;

pub(super) use walk::scan;
use super::model::MethodRef;
use serde_json::Value;
use std::collections::BTreeMap;

pub(super) struct CallFact {
    pub target: MethodRef,
    pub line: usize,
    pub receiver: Option<String>,
    pub cleanup: bool,
    pub position: usize,
    pub branch: Vec<String>,
    pub statement: Option<String>,
    pub mutation: Option<String>,
}

/// What a method does with one parameter.
#[derive(Default)]
pub(super) struct Use {
    pub fields: Vec<String>,
    pub forwards: Vec<(MethodRef, usize)>,
    pub opaque: bool,
}

/// The fields read of one object.
pub(super) struct Read {
    pub ty: usize,
    pub line: usize,
    pub fields: Vec<String>,
    pub decided: Vec<String>,
}

#[derive(Default)]
pub(super) struct Body {
    pub calls: Vec<CallFact>,
    pub uses: BTreeMap<usize, Use>,
    pub own_fields: Vec<String>,
    pub decisions: Vec<Value>,
    pub reads: Vec<(String, Read)>,
    pub references: Vec<MethodRef>,
    pub returns_field: Option<String>,
}

pub(super) fn add<T: PartialEq>(set: &mut Vec<T>, value: T) {
    if !set.contains(&value) {
        set.push(value);
    }
}
