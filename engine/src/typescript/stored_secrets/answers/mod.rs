//! Where values leave for the client, and what is reported there.
mod app;
mod frameworks;
mod markup;
mod packages;
mod roots;

use super::eval::{Exposed, Frame, Machine};
use super::state::answering::Finding;
use super::value::{Object, Value};
use crate::typescript::syntax::{Entry, Kind, Node};

/// Where the secrets of an answer are written.
type Places = Vec<(u32, Vec<Exposed>)>;

/// The expression that one of `JSON.stringify`, `json` or `data` wraps.
fn wrapped<'a>(callee: &Node, arguments: &'a [Node]) -> &'a [Node] {
    let wraps = match &callee.kind {
        Kind::Member(object, name) => {
            matches!(&object.kind, Kind::Name(global) if global == "JSON")
                && matches!(name.as_str(), "stringify" | "parse")
        }
        Kind::Name(wrapper) => matches!(wrapper.as_str(), "json" | "data" | "defer"),
        _ => false,
    };
    if wraps {
        arguments.get(..arguments.len().min(1)).unwrap_or_default()
    } else {
        &[]
    }
}

/// The parts that an expression is written of, and whether each is spread.
fn parts(node: &Node) -> Vec<(&Node, bool)> {
    let spread = |entry: &Entry| entry.key.is_none();
    match &node.kind {
        Kind::Object(entries) => entries.iter().map(|entry| (&entry.value, spread(entry))).collect(),
        Kind::Array(items) => items.iter().map(|item| (item, false)).collect(),
        Kind::Choice(_, one, other) | Kind::Logical(one, other) => vec![(one, false), (other, false)],
        Kind::Call(callee, arguments) => wrapped(callee, arguments).iter().map(|one| (one, false)).collect(),
        _ => Vec::new(),
    }
}

/// The columns that were found.
fn summed(exposed: &[Exposed]) -> Vec<String> {
    let mut columns: Vec<String> = Vec::new();
    for one in exposed {
        if !columns.contains(&one.column) {
            columns.push(one.column.clone());
        }
    }
    columns
}

impl Machine<'_> {
    fn wanted(&self, value: &Value, wanted: &[String]) -> Vec<Exposed> {
        let found = self.exposed(value, self.answering.excluding);
        found.into_iter().filter(|one| wanted.contains(&one.column)).collect()
    }

    /// The parts of a written expression that hold the secrets.
    fn locate(&mut self, frame: &mut Frame, node: &Node, (value, wanted): (&Value, &[String])) -> Places {
        if let Kind::Await(inner) = &node.kind {
            return self.locate(frame, inner, (value, wanted));
        }
        let mut found = Vec::new();
        for (part, is_spread) in parts(node) {
            let mut inner = self.eval(frame, part);
            if is_spread {
                inner = self.copy(&inner, false, 0);
            }
            if !self.wanted(&inner, wanted).is_empty() {
                found.extend(self.locate(frame, part, (&inner, wanted)));
            }
        }
        if found.is_empty() {
            found.push((node.at, self.wanted(value, wanted)));
        }
        found
    }

    fn origins(&self, exposed: &[Exposed]) -> Vec<usize> {
        let rows = exposed.iter().filter_map(|one| match self.heap.get(one.row) {
            Object::Row(row) => Some(row.origin),
            _ => None,
        });
        rows.collect()
    }

    fn report(&mut self, (module, at): (usize, u32), exposed: &[Exposed], token: bool) {
        let Some(first) = exposed.first() else {
            return;
        };
        let row = match self.heap.get(first.row) {
            Object::Row(row) => (**row).clone(),
            _ => return,
        };
        let finding = Finding {
            module,
            at,
            columns: summed(exposed),
            origins: self.origins(exposed),
            row,
            token,
            excluding: self.answering.excluding,
        };
        self.found.all.push(finding);
    }

    fn sink(&mut self, frame: &mut Frame, (node, value): (&Node, &Value), token: bool) {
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
        for (at, parts) in self.locate(frame, node, (&value, &wanted)) {
            self.report((frame.module, at), &parts, token);
        }
    }

    /// Evaluates what is sent to the client.
    pub fn answer(&mut self, frame: &mut Frame, node: &Node) -> Value {
        let value = self.eval(frame, node);
        self.sink(frame, (node, &value), false);
        value
    }

    /// Evaluates what is put into a token that its holder can read.
    pub fn token(&mut self, frame: &mut Frame, node: &Node) {
        let value = self.eval(frame, node);
        self.sink(frame, (node, &value), true);
    }

    /// A row that a caller gave to a function which sends it is reported where the caller gives it.
    pub fn relocate(&mut self, frame: &mut Frame, (nodes, arguments): (&[Node], &[Value]), before: usize) {
        if self.found.all.len() == before {
            return;
        }
        let given: Vec<Vec<usize>> = arguments
            .iter()
            .map(|value| self.origins(&self.exposed(value, false)))
            .collect();
        for at in before..self.found.all.len() {
            let finding = &self.found.all[at];
            let source = given
                .iter()
                .position(|origins| finding.origins.iter().all(|one| origins.contains(one)));
            let columns = finding.columns.clone();
            if let Some((node, value)) = source.and_then(|at| Some((nodes.get(at)?, arguments.get(at)?))) {
                self.move_to_caller(frame, (node, value), (at, &columns));
            }
        }
    }

    fn move_to_caller(&mut self, frame: &mut Frame, (node, value): (&Node, &Value), (at, columns): (usize, &[String])) {
        if let Some((place, _)) = self.locate(frame, node, (value, columns)).first() {
            self.found.all[at].module = frame.module;
            self.found.all[at].at = *place;
        }
    }
}
