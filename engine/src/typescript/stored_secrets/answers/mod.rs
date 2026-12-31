//! Where values leave for the client, and what is reported there.
mod app;
mod frameworks;
mod markup;
mod packages;
mod roots;

use super::eval::{Exposed, Frame, Machine};
use super::value::{Closure, Object, Row, Schema, Value};
use crate::typescript::syntax::{Kind, Node};
use std::sync::Arc;

/// How the answers of the running entry are written.
#[derive(Clone, Default)]
pub struct Answering {
    /// `ClassSerializerInterceptor` runs, so `@Exclude()` counts.
    pub excluding: bool,
    /// The schema that the answer is written with.
    pub keep: Option<Schema>,
    /// Something that cannot be read changes the answer.
    pub silent: bool,
}

/// A handler that waits until every module has run.
pub struct Entry {
    pub closure: Arc<Closure>,
    pub arguments: Vec<Value>,
    pub answers: bool,
    pub answering: Answering,
}

/// What holds for every route of the project.
#[derive(Default)]
pub struct Facts {
    /// What the sign-in of the app puts on the request.
    pub user: Option<Value>,
    /// Passport loads the user from the session.
    pub deserialized: bool,
    /// Some code of the app puts its own user on the request.
    pub assigns_user: bool,
    pub unreadable_middleware: bool,
    pub excluding_all: bool,
    pub unreadable_interceptor: bool,
    /// The app rewrites every JSON answer of its server.
    pub replaced_json: bool,
    pub sessions: Vec<Value>,
}

pub struct Finding {
    pub module: usize,
    pub at: u32,
    pub columns: Vec<String>,
    pub origins: Vec<usize>,
    pub row: Row,
    pub token: bool,
    pub excluding: bool,
}

#[derive(Default)]
pub struct Found {
    pub all: Vec<Finding>,
}

impl Machine<'_> {
    fn wanted(&self, value: &Value, wanted: &[String]) -> Vec<Exposed> {
        let found = self.exposed(value, self.answering.excluding);
        found.into_iter().filter(|one| wanted.contains(&one.column)).collect()
    }

    /// The parts of a written expression that hold the secrets.
    fn locate(&mut self, frame: &mut Frame, node: &Node, value: &Value, wanted: &[String]) -> Vec<(u32, Vec<Exposed>)> {
        let spread = |entry: &crate::typescript::syntax::Entry| entry.key.is_none();
        let parts: Vec<(&Node, bool)> = match &node.kind {
            Kind::Await(inner) => return self.locate(frame, inner, value, wanted),
            Kind::Object(entries) => entries.iter().map(|entry| (&entry.value, spread(entry))).collect(),
            Kind::Array(items) => items.iter().map(|item| (item, false)).collect(),
            Kind::Choice(_, one, other) | Kind::Logical(one, other) => vec![(one, false), (other, false)],
            Kind::Call(callee, arguments) => match &callee.kind {
                Kind::Member(object, name)
                    if matches!(&object.kind, Kind::Name(global) if global == "JSON")
                        && matches!(name.as_str(), "stringify" | "parse") =>
                {
                    arguments.iter().take(1).map(|one| (one, false)).collect()
                }
                Kind::Name(wrapper) if matches!(wrapper.as_str(), "json" | "data" | "defer") => {
                    arguments.iter().take(1).map(|one| (one, false)).collect()
                }
                _ => Vec::new(),
            },
            _ => Vec::new(),
        };
        let mut found = Vec::new();
        for (part, is_spread) in parts {
            let mut inner = self.eval(frame, part);
            if is_spread {
                inner = self.copy(&inner, false, 0);
            }
            if !self.wanted(&inner, wanted).is_empty() {
                found.extend(self.locate(frame, part, &inner, wanted));
            }
        }
        if found.is_empty() {
            found.push((node.at, self.wanted(value, wanted)));
        }
        found
    }

    fn report(&mut self, frame: &Frame, at: u32, exposed: &[Exposed], token: bool) {
        let Some(first) = exposed.first() else {
            return;
        };
        let row = match self.heap.get(first.row) {
            Object::Row(row) => (**row).clone(),
            _ => return,
        };
        let mut columns: Vec<String> = Vec::new();
        let mut origins = Vec::new();
        for one in exposed {
            if !columns.contains(&one.column) {
                columns.push(one.column.clone());
            }
            if let Object::Row(row) = self.heap.get(one.row) {
                origins.push(row.origin);
            }
        }
        let excluding = self.answering.excluding;
        let module = frame.module;
        self.found.all.push(Finding {
            module,
            at,
            columns,
            origins,
            row,
            token,
            excluding,
        });
    }

    fn sink(&mut self, frame: &mut Frame, node: &Node, value: &Value, token: bool) {
        if self.answering.silent || (self.facts.replaced_json && !token) {
            return;
        }
        let value = match self.answering.keep.clone() {
            Some(schema) if !token => self.keep(value, &schema),
            _ => value.clone(),
        };
        let exposed = self.exposed(&value, self.answering.excluding && !token);
        if exposed.is_empty() {
            return;
        }
        let wanted: Vec<String> = exposed.iter().map(|one| one.column.clone()).collect();
        for (at, parts) in self.locate(frame, node, &value, &wanted) {
            self.report(frame, at, &parts, token);
        }
    }

    /// Evaluates what is sent to the client.
    pub fn answer(&mut self, frame: &mut Frame, node: &Node) -> Value {
        let value = self.eval(frame, node);
        self.sink(frame, node, &value, false);
        value
    }

    /// Evaluates what is put into a token that its holder can read.
    pub fn token(&mut self, frame: &mut Frame, node: &Node) {
        let value = self.eval(frame, node);
        self.sink(frame, node, &value, true);
    }

    /// A row that a caller gave to a function which sends it is reported where the caller gives it.
    pub fn relocate(&mut self, frame: &mut Frame, nodes: &[Node], arguments: &[Value], before: usize) {
        if self.found.all.len() == before {
            return;
        }
        let given: Vec<Vec<usize>> = arguments
            .iter()
            .map(|value| {
                let exposed = self.exposed(value, false);
                let origins = exposed.iter().filter_map(|one| match self.heap.get(one.row) {
                    Object::Row(row) => Some(row.origin),
                    _ => None,
                });
                origins.collect()
            })
            .collect();
        for at in before..self.found.all.len() {
            let finding = &self.found.all[at];
            let source = given
                .iter()
                .position(|origins| finding.origins.iter().all(|one| origins.contains(one)));
            let columns = finding.columns.clone();
            let Some((node, value)) = source.and_then(|at| Some((nodes.get(at)?, arguments.get(at)?))) else {
                continue;
            };
            if let Some((place, _)) = self.locate(frame, node, value, &columns).first() {
                self.found.all[at].module = frame.module;
                self.found.all[at].at = *place;
            }
        }
    }
}
