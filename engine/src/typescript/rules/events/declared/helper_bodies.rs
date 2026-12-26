//! `helper-bodies.mts`: whether a function that is given an emitter takes care of its errors, itself or through the
//! functions it passes the emitter on to.
use super::super::emitter_modules::{
    HANDLING_LIBRARIES, HELPER_HANDLING_NAMES, STREAM_WAITERS, is_chainable_method, is_listen_method,
};
use crate::typescript::rules::effects::packages::package_from_path;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::{Types, is_declaration_file};
use crate::typescript::rules::typed::values::calls::compiler_kind;
use crate::typescript::types::nodes::{NodeTable, parse_handle};
use crate::typescript::types::tables::kind;
use std::collections::{HashSet, VecDeque};

const MAX_DEPTH: usize = 3;
const PROPERTY_MODIFIERS: [u32; 5] = [
    kind::PUBLIC_KEYWORD,
    kind::PRIVATE_KEYWORD,
    kind::PROTECTED_KEYWORD,
    kind::READONLY_KEYWORD,
    kind::OVERRIDE_KEYWORD,
];

/// The name an emitter has inside a helper; `field` when it is also a property of the helper's class.
struct Target {
    name: String,
    field: bool,
}

/// A function that is given the emitter as the argument at `index`.
struct Helper {
    declaration: Option<String>,
    index: usize,
    depth: usize,
}

struct Body<'t> {
    table: &'t NodeTable,
    target: Target,
}

fn is_call(table: &NodeTable, node: u32) -> bool {
    matches!(table.kind(node), kind::CALL_EXPRESSION | kind::NEW_EXPRESSION)
}

impl Body<'_> {
    /// The object and the name of a property access.
    fn access(&self, node: u32) -> Option<(u32, String)> {
        if self.table.kind(node) != kind::PROPERTY_ACCESS_EXPRESSION {
            return None;
        }
        let name = self.table.child(node, "name").and_then(|name| self.table.text(name))?;
        Some((self.table.child(node, "expression")?, name.into_owned()))
    }

    fn name_of(&self, node: u32) -> Option<String> {
        if self.table.kind(node) == kind::IDENTIFIER {
            self.table.text(node).map(std::borrow::Cow::into_owned)
        } else {
            self.access(node).map(|(_, name)| name)
        }
    }

    fn is_target(&self, node: u32) -> bool {
        if self.table.kind(node) == kind::IDENTIFIER {
            return self.table.text(node).as_deref() == Some(self.target.name.as_str());
        }
        self.target.field
            && self
                .access(node)
                .is_some_and(|(object, name)| self.table.kind(object) == kind::THIS_KEYWORD && name == self.target.name)
    }

    fn passes(&self, callee: u32, arguments: &[u32]) -> bool {
        let Some(name) = self.name_of(callee) else { return false };
        if STREAM_WAITERS.contains(&name.as_str()) {
            return arguments.iter().any(|argument| self.is_target(*argument));
        }
        HELPER_HANDLING_NAMES.contains(&name.as_str())
            && arguments.first().is_some_and(|argument| self.is_target(*argument))
    }

    fn chained_receiver(&self, receiver: u32) -> u32 {
        let mut current = receiver;
        while self.table.kind(current) == kind::CALL_EXPRESSION {
            let access = self
                .table
                .child(current, "expression")
                .and_then(|callee| self.access(callee));
            match access.filter(|(_, name)| is_chainable_method(Some(name))) {
                Some((object, _)) => current = object,
                None => break,
            }
        }
        current
    }

    fn listens(&self, callee: u32, arguments: &[u32]) -> bool {
        let Some((object, _)) = self.access(callee).filter(|(_, name)| is_listen_method(Some(name))) else {
            return false;
        };
        let is_text = |node: u32| {
            matches!(
                self.table.kind(node),
                kind::STRING_LITERAL | kind::NO_SUBSTITUTION_TEMPLATE_LITERAL
            )
        };
        let errors = arguments
            .first()
            .is_some_and(|event| is_text(*event) && self.table.text(*event).as_deref() == Some("error"));
        errors && self.is_target(self.chained_receiver(object))
    }

    fn handles(&self, node: u32) -> bool {
        let expression = self.table.child(node, "expression");
        match self.table.kind(node) {
            kind::FOR_OF_STATEMENT => {
                self.table.child(node, "awaitModifier").is_some()
                    && expression.is_some_and(|iterated| self.is_target(iterated))
            }
            kind::CALL_EXPRESSION => {
                let arguments = self.table.listed(node, "arguments");
                expression.is_some_and(|callee| self.passes(callee, &arguments) || self.listens(callee, &arguments))
            }
            _ => false,
        }
    }

    /// Whether the code under a node takes care of the emitter, else the calls it passes the emitter to.
    fn inspect(&self, root: u32) -> Result<(), Vec<(u32, usize)>> {
        let mut pending = vec![root];
        let mut passed = Vec::new();
        while let Some(node) = pending.pop() {
            if self.handles(node) {
                return Ok(());
            }
            if is_call(self.table, node) {
                let index = self
                    .table
                    .listed(node, "arguments")
                    .into_iter()
                    .position(|argument| self.is_target(argument));
                passed.extend(index.map(|index| (node, index)));
            }
            pending.extend(self.table.children(node));
        }
        Err(passed)
    }
}

impl Types {
    /// Whether a helper takes care of the emitter, else the helpers it passes the emitter on to.
    fn inspect_helper(&mut self, helper: &Helper) -> Result<(), Vec<Helper>> {
        let place = helper
            .declaration
            .as_deref()
            .and_then(parse_handle)
            .map(|(node, _, path)| (node, path.to_string()));
        let Some((function, path)) = place else {
            return Err(Vec::new());
        };
        let library = package_from_path(&path);
        if library.is_some() || is_declaration_file(&path) {
            return if library.is_some_and(|library| HANDLING_LIBRARIES.contains(&library.as_str())) {
                Ok(())
            } else {
                Err(Vec::new())
            };
        }
        let Some(table) = self.table_of(&path) else {
            return Err(Vec::new());
        };
        let parameter = table.listed(function, "parameters").get(helper.index).copied();
        let name = parameter
            .and_then(|parameter| table.child(parameter, "name"))
            .filter(|name| table.kind(*name) == kind::IDENTIFIER);
        let (Some(parameter), Some(name), Some(body)) = (
            parameter,
            name.and_then(|name| table.text(name)),
            table.child(function, "body"),
        ) else {
            return Err(Vec::new());
        };
        let field = table.kind(function) == kind::CONSTRUCTOR
            && PROPERTY_MODIFIERS
                .iter()
                .any(|modifier| table.has_modifier(parameter, *modifier));
        let root = if field {
            table.parent(function).unwrap_or(body)
        } else {
            body
        };
        let passed = Body {
            table: &table,
            target: Target {
                name: name.into_owned(),
                field,
            },
        }
        .inspect(root);
        passed.map_err(|calls| {
            let next = |(call, index)| Helper {
                declaration: self.resolved_declaration_of(&table.handle(call, &path)),
                index,
                depth: helper.depth + 1,
            };
            calls.into_iter().map(next).collect()
        })
    }

    /// `helperOutcome`: whether the function a call reaches takes care of the emitter at this position of its
    /// arguments; `None` without types.
    pub fn helper_handles(&mut self, call: Node, index: usize) -> Option<bool> {
        let handle = self.handle_at(Some(compiler_kind(call)), call.start(), call.end())?;
        let mut seen = HashSet::new();
        let mut pending = VecDeque::from([Helper {
            declaration: self.resolved_declaration_of(&handle),
            index,
            depth: 0,
        }]);
        while let Some(helper) = pending.pop_front() {
            if !seen.insert((helper.declaration.clone(), helper.index)) {
                continue;
            }
            match self.inspect_helper(&helper) {
                Ok(()) => return Some(true),
                Err(next) => pending.extend(next.into_iter().filter(|next| next.depth <= MAX_DEPTH)),
            }
        }
        Some(false)
    }
}
