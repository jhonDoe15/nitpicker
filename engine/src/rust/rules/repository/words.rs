//! The words a `Command` is given: written out, or passed to the helper that builds it.
use super::command::is_current_folder;
use crate::git_commands::{Helpers, Word};
use crate::rust::rules::support::{Origin, View, arguments, bound, callee, origin, outer_function, receiver};
use std::collections::HashMap;

/// The bodies a command may be built in.
const BODIES: &[&str] = &["function_item", "closure_expression"];
/// Calls that hand on the words of what they are called on.
const PASSING: &[&str] = &[
    "as_ref",
    "as_slice",
    "as_str",
    "clone",
    "into",
    "into_iter",
    "iter",
    "to_string",
    "to_owned",
    "to_vec",
];
/// How many variables deep a value is followed.
const DEPTH: usize = 4;

/// The calls and functions of a file by name.
pub struct Commands<'v, 'f> {
    pub view: &'v View<'f>,
    calls: HashMap<&'f str, Vec<u32>>,
    functions: HashMap<&'f str, Vec<u32>>,
}

/// The parameters of a function or closure, `self` left out: a node each, with the names it binds.
fn parameters(view: &View, body: u32) -> Vec<Vec<String>> {
    let Some(list) = view.field(body, "parameters") else {
        return Vec::new();
    };
    let taken = view
        .children(list)
        .iter()
        .filter(|each| !matches!(view.kind(**each), "self_parameter" | "attribute_item"));
    taken
        .map(|each| bound(view, view.field(*each, "pattern").unwrap_or(*each)))
        .collect()
}

impl<'v, 'f> Commands<'v, 'f> {
    pub fn of(view: &'v View<'f>) -> Commands<'v, 'f> {
        let mut commands = Commands {
            view,
            calls: HashMap::new(),
            functions: HashMap::new(),
        };
        for node in view.all() {
            match view.kind(node) {
                "call_expression" => {
                    if let Some(name) = callee(view, node) {
                        commands.calls.entry(name).or_default().push(node);
                    }
                }
                "function_item" => {
                    if let Some(name) = view.field(node, "name") {
                        commands.functions.entry(view.text(name)).or_default().push(node);
                    }
                }
                _ => {}
            }
        }
        commands
    }

    /// The functions of a name the file declares.
    pub fn declared(&self, name: &str) -> &[u32] {
        self.functions.get(name).map_or(&[], Vec::as_slice)
    }

    /// The function or closure around a node whose calls say what its parameters hold; a closure without parameters
    /// and without a name, as in `retry(|| ..)`, is part of the function it stands in.
    pub fn around(&self, node: u32) -> Option<u32> {
        let mut at = self.view.parent(node);
        while let Some(outer) = at {
            if BODIES.contains(&self.view.kind(outer)) && !self.is_inline(outer) {
                return Some(outer);
            }
            at = self.view.parent(outer);
        }
        None
    }

    fn is_inline(&self, body: u32) -> bool {
        let view = self.view;
        let named = view
            .parent(body)
            .is_some_and(|holder| view.kind(holder) == "let_declaration");
        view.kind(body) == "closure_expression" && !named && parameters(view, body).is_empty()
    }

    fn is_parameter(&self, used: u32) -> bool {
        let name = self.view.text(used);
        let own = self
            .around(used)
            .map(|body| parameters(self.view, body))
            .unwrap_or_default();
        own.iter().any(|names| names.iter().any(|each| each == name))
    }

    /// The value of a variable or constant, when it is neither a parameter nor given in a pattern.
    pub fn value(&self, used: u32) -> Option<u32> {
        let view = self.view;
        let name = view.text(used);
        match origin(view, used, name) {
            Origin::Value(value) => view
                .parent(value)
                .filter(|holder| view.kind(*holder) == "let_declaration")
                .map(|_| value),
            Origin::Parameter => None,
            Origin::Unknown => view
                .all()
                .filter(|node| matches!(view.kind(*node), "const_item" | "static_item"))
                .find(|item| view.field(*item, "name").is_some_and(|at| view.text(at) == name))
                .and_then(|item| view.field(item, "value")),
        }
    }

    /// The node under `&`, parentheses and calls that hand on the same words.
    fn plain(&self, node: u32) -> u32 {
        let view = self.view;
        let mut at = node;
        loop {
            let inner = match view.kind(at) {
                "reference_expression" | "parenthesized_expression" => view.children(at).last().copied(),
                "call_expression" if callee(view, at).is_some_and(|name| PASSING.contains(&name)) => receiver(view, at),
                _ => None,
            };
            match inner {
                Some(inner) => at = inner,
                None => return at,
            }
        }
    }

    /// The word an `arg(..)` or an element of a list gives.
    pub fn word(&self, node: u32) -> Word {
        self.word_at(node, DEPTH)
    }

    fn word_at(&self, node: u32, depth: usize) -> Word {
        let view = self.view;
        let node = self.plain(node);
        match view.kind(node) {
            _ if is_current_folder(view.text(node)) => Word::Known(".".to_string()),
            "string_literal" => {
                let text = view.text(node);
                let inner = text.strip_prefix('"').and_then(|text| text.strip_suffix('"'));
                inner.map_or(Word::Unknown, |text| Word::Known(text.to_string()))
            }
            "identifier" if depth > 0 && self.is_parameter(node) => Word::Parameter(view.text(node).to_string()),
            "identifier" if depth > 0 => match self.looped(node) {
                Some(list) => self.elements(list, depth - 1),
                None => self
                    .value(node)
                    .map_or(Word::Unknown, |value| self.word_at(value, depth - 1)),
            },
            _ => Word::Unknown,
        }
    }

    /// The list a loop goes over, when a name is the loop's variable.
    fn looped(&self, used: u32) -> Option<u32> {
        let view = self.view;
        let name = view.text(used);
        let mut at = view.parent(used);
        while let Some(outer) = at.filter(|outer| !BODIES.contains(&view.kind(*outer))) {
            let binds = view.kind(outer) == "for_expression"
                && view
                    .field(outer, "pattern")
                    .is_some_and(|pattern| view.text(pattern).trim_start_matches('&') == name);
            if binds {
                return view.field(outer, "value");
            }
            at = view.parent(outer);
        }
        None
    }

    fn elements(&self, list: u32, depth: usize) -> Word {
        let view = self.view;
        let list = self.plain(list);
        if view.kind(list) == "identifier" && depth > 0 && !self.is_parameter(list) && self.added(list, 0).is_empty() {
            return self
                .value(list)
                .map_or(Word::Unknown, |value| self.elements(value, depth - 1));
        }
        if view.kind(list) == "macro_invocation" && view.text(list).starts_with("vec!") {
            return Word::Any(
                self.collected(list)
                    .iter()
                    .map(|element| self.list_at(*element, depth))
                    .collect(),
            );
        }
        if view.kind(list) != "array_expression" || view.nodes[list as usize].marks.contains("repeat") {
            return Word::Unknown;
        }
        Word::Any(
            view.children(list)
                .iter()
                .map(|element| self.list_at(*element, depth))
                .collect(),
        )
    }

    /// What a `vec![..]` holds.
    fn collected(&self, made: u32) -> &'v [u32] {
        let view = self.view;
        let list = view
            .children(made)
            .iter()
            .find(|part| view.kind(**part) == "token_tree");
        list.map(|list| view.children(*list)).unwrap_or_default()
    }

    /// The words an `args(..)` gives.
    pub fn list(&self, node: u32) -> Vec<Word> {
        self.list_at(node, DEPTH)
    }

    fn list_at(&self, node: u32, depth: usize) -> Vec<Word> {
        let view = self.view;
        let node = self.plain(node);
        match view.kind(node) {
            "array_expression" if !view.nodes[node as usize].marks.contains("repeat") => view
                .children(node)
                .iter()
                .map(|part| self.word_at(*part, depth))
                .collect(),
            "macro_invocation" if view.text(node).starts_with("vec!") => self
                .collected(node)
                .iter()
                .map(|part| self.word_at(*part, depth))
                .collect(),
            "identifier" if depth > 0 && !self.is_parameter(node) && self.looped(node).is_none() => {
                match self.value(node) {
                    Some(value) => [self.list_at(value, depth - 1), self.added(node, depth - 1)].concat(),
                    _ => vec![Word::Unknown],
                }
            }
            _ => vec![self.word_at(node, depth)],
        }
    }

    /// The words that calls such as `push` in the same function put at the end of a list.
    fn added(&self, used: u32, depth: usize) -> Vec<Word> {
        let view = self.view;
        let name = view.text(used);
        let mut found = Vec::new();
        for call in outer_function(view, used)
            .into_iter()
            .flat_map(|function| view.below(function))
        {
            if view.kind(call) != "call_expression" || !receiver(view, call).is_some_and(|on| view.text(on) == name) {
                continue;
            }
            match (callee(view, call), &arguments(view, call)[..]) {
                (Some("push"), [word]) => found.push(self.word_at(*word, depth)),
                (Some("append" | "extend" | "extend_from_slice"), [list]) => found.extend(self.list_at(*list, depth)),
                (Some("insert"), _) => found.push(Word::Unknown),
                _ => {}
            }
        }
        found
    }
}

impl Helpers for Commands<'_, '_> {
    type Place = u32;
    type Call = u32;

    fn calls(&self, place: u32) -> Vec<u32> {
        let view = self.view;
        let Some(body) = self.around(place) else {
            return Vec::new();
        };
        let name = match view.kind(body) {
            "function_item" => view.field(body, "name"),
            _ => view
                .parent(body)
                .filter(|holder| view.kind(*holder) == "let_declaration")
                .and_then(|holder| view.field(holder, "pattern")),
        };
        let calls = name.and_then(|name| self.calls.get(view.text(name)));
        let count = parameters(view, body).len();
        calls
            .into_iter()
            .flatten()
            .filter(|call| arguments(view, **call).len() == count)
            .copied()
            .collect()
    }

    fn given(&self, place: u32, call: u32, parameter: &str) -> Vec<Word> {
        let view = self.view;
        let taken = self
            .around(place)
            .map(|body| parameters(view, body))
            .unwrap_or_default();
        let at = taken
            .iter()
            .position(|names| names.iter().any(|name| name == parameter));
        let given = at.and_then(|at| arguments(view, call).get(at).copied());
        given.map_or(vec![Word::Unknown], |given| self.list(given))
    }

    fn place(&self, call: u32) -> u32 {
        call
    }
}
