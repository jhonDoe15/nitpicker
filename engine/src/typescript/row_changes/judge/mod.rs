//! The changes of a file that the library drops.
mod deletes;
mod uses;
mod writes;

use super::flow::Flow;
use super::values::syntax::bare;
use super::values::{Doc, Value};
use crate::behaviours::{Answer, for_source};
use crate::engine::report;
use oxc_ast::ast::Expression;
use oxc_span::{GetSpan, Span};
use serde_json::{Map, Value as Json, json};
use std::collections::{BTreeMap, HashSet};
use uses::Reading;

/// One change, before the version of its library is asked for.
pub struct Change {
    pub at: Span,
    pub model: usize,
    /// The model and the field, such as `User.password`.
    pub subject: String,
    pub behaviour: &'static str,
    pub message: String,
}

pub struct Judge<'f, 'p, 'a> {
    pub flow: &'f mut Flow<'p, 'a>,
    pub reading: Reading<'a>,
}

impl<'f, 'p, 'a> Judge<'f, 'p, 'a> {
    pub fn new(flow: &'f mut Flow<'p, 'a>) -> Judge<'f, 'p, 'a> {
        let reading = Reading::of(flow.project);
        Judge { flow, reading }
    }

    /// The row that an expression holds, awaited.
    pub fn row(&mut self, file: usize, object: &'a Expression<'a>) -> Option<Doc> {
        match self.flow.eval(file, object) {
            Value::Doc(doc) => Some((*doc).clone()),
            _ => None,
        }
    }

    /// The part of a chain such as `user.team` that a copy is made from: its innermost row.
    pub fn whole(&mut self, file: usize, object: &'a Expression<'a>) -> &'a str {
        let mut found = bare(object);
        let mut inner = found;
        loop {
            inner = match inner {
                Expression::StaticMemberExpression(member) => bare(&member.object),
                Expression::ComputedMemberExpression(member) => bare(&member.object),
                _ => break,
            };
            if self.row(file, inner).is_some() {
                found = inner;
            }
        }
        self.text(file, found)
    }

    pub fn text(&self, file: usize, expression: &'a Expression<'a>) -> &'a str {
        let span = bare(expression).span();
        &self.flow.project.files[file].parsed.text[span.start as usize..span.end as usize]
    }

    pub fn subject(&self, doc: &Doc, field: &str) -> String {
        let model = &self.flow.world.models[doc.model];
        let parts = [model.name.as_str()]
            .into_iter()
            .chain(doc.path.iter().map(String::as_str))
            .chain([field]);
        parts.collect::<Vec<_>>().join(".")
    }

    pub fn findings(&mut self, file: usize) -> Vec<Json> {
        let mut changes: BTreeMap<u32, Change> = BTreeMap::new();
        let found = &self.flow.project.files[file];
        for (_, kind) in found.all().collect::<Vec<_>>() {
            let change = self.deleted(file, kind).or_else(|| self.written(file, kind));
            if let Some(change) = change {
                changes.entry(change.at.start).or_insert(change);
            }
        }
        let mut holds: HashSet<(String, bool)> = HashSet::new();
        let mut asked: HashSet<String> = HashSet::new();
        let found = &self.flow.project.files[file];
        changes
            .into_values()
            .filter(|change| {
                let id = self.flow.world.models[change.model].behaviour(change.behaviour);
                if asked.insert(id.clone()) {
                    holds.insert((id.clone(), for_source(&id, &found.path) == Answer::Holds));
                }
                holds.contains(&(id, true))
            })
            .map(|change| {
                let parsed = found.parsed;
                let start = change.at.start;
                let column = parsed.lines.column_utf16(parsed.text, start) as usize + 1;
                let at = (parsed.lines.line(start) as usize, column);
                let mut data = Map::new();
                data.insert("subject".to_string(), json!(change.subject));
                report::finding(&found.relative, super::COMMAND, at, None, &change.message, data)
            })
            .collect()
    }
}
