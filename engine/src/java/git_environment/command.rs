//! The words a `ProcessBuilder` is given: written out, collected in a list first, or passed to the helper that
//! creates it.
use super::builder::is_current_folder;
use crate::engine::source::{SourceFile, ancestor, named_children, walk};
use crate::git_commands::Word;
use crate::java::helpers::{METHODS, call_name};
use crate::java::types::expr::{literal_text, unwrap};
use std::collections::HashMap;
use tree_sitter::Node;

/// Calls that hand on the words of what they are called on.
const PASSING: &[&str] = &["collect", "stream", "toArray", "toList"];
/// Calls that hold the words they are given.
const HOLDING: &[&str] = &["asList", "copyOf", "of", "stream"];
/// What `looped` stops at: loops, and lambdas, whose bodies are methods of their own.
const LOOPS: &[&str] = &["enhanced_for_statement", "lambda_expression"];
/// How many variables deep a value is followed.
pub const DEPTH: usize = 6;

/// The method calls and declarations of a file.
pub struct Commands<'f, 't> {
    pub file: &'f SourceFile,
    pub calls: HashMap<&'f str, Vec<Node<'t>>>,
    declarations: HashMap<&'f str, Vec<Node<'t>>>,
    methods: HashMap<&'f str, Vec<Node<'t>>>,
}

/// The arguments of a call or creation, comments left out.
pub fn arguments<'t>(call: Node<'t>) -> Vec<Node<'t>> {
    let list = call.child_by_field_name("arguments");
    let given = list.map(named_children).unwrap_or_default();
    given
        .into_iter()
        .filter(|argument| !argument.kind().ends_with("comment"))
        .map(unwrap)
        .collect()
}

pub fn parameters<'t>(method: Node<'t>) -> Vec<Node<'t>> {
    let list = method
        .child_by_field_name("parameters")
        .map(named_children)
        .unwrap_or_default();
    list.into_iter()
        .filter(|each| matches!(each.kind(), "formal_parameter" | "spread_parameter"))
        .collect()
}

pub fn parameter_name<'f>(file: &'f SourceFile, parameter: Node) -> &'f str {
    let declarator = named_children(parameter)
        .into_iter()
        .find(|part| part.kind() == "variable_declarator");
    let holder = declarator.unwrap_or(parameter);
    holder
        .child_by_field_name("name")
        .map(|name| file.text_of(name))
        .unwrap_or_default()
}

impl<'f, 't> Commands<'f, 't> {
    pub fn of(file: &'f SourceFile) -> Commands<'f, 'f> {
        let mut commands = Commands {
            file,
            calls: HashMap::new(),
            declarations: HashMap::new(),
            methods: HashMap::new(),
        };
        walk(file.tree.root_node(), |node| match node.kind() {
            "method_invocation" => commands.calls.entry(call_name(file, node)).or_default().push(node),
            "variable_declarator" => {
                let name = node
                    .child_by_field_name("name")
                    .map(|name| file.text_of(name))
                    .unwrap_or_default();
                commands.declarations.entry(name).or_default().push(node);
            }
            "method_declaration" => {
                let name = node
                    .child_by_field_name("name")
                    .map(|name| file.text_of(name))
                    .unwrap_or_default();
                commands.methods.entry(name).or_default().push(node);
            }
            _ => {}
        });
        commands
    }

    /// The methods of a name the file declares.
    pub fn declared(&self, name: &str) -> &[Node<'t>] {
        self.methods.get(name).map_or(&[], Vec::as_slice)
    }

    /// The method, constructor or, in an initializer, the class body around a node.
    pub fn around(&self, node: Node<'t>) -> Node<'t> {
        ancestor(node, METHODS)
            .or_else(|| ancestor(node, &["class_body"]))
            .unwrap_or(node)
    }

    /// The last declarator of a variable before its use in the same method, or the field of that name.
    pub fn declarator(&self, used: Node<'t>) -> Option<Node<'t>> {
        let named = self.declarations.get(self.file.text_of(used))?;
        let method = self.around(used);
        let local = named
            .iter()
            .rev()
            .find(|each| self.around(**each) == method && each.start_byte() < used.start_byte() && !is_field(**each));
        local.or_else(|| named.iter().find(|each| is_field(**each))).copied()
    }

    /// The calls on a variable of a method, `list.add(..)`, in order.
    pub fn calls_on(&self, name: &str, method: Node<'t>) -> Vec<Node<'t>> {
        let mut found: Vec<Node> = self
            .calls
            .values()
            .flatten()
            .filter(|call| method.byte_range().contains(&call.start_byte()))
            .filter(|call| {
                let object = call.child_by_field_name("object").map(unwrap);
                object.is_some_and(|object| object.kind() == "identifier" && self.file.text_of(object) == name)
            })
            .copied()
            .collect();
        found.sort_by_key(|call| call.end_byte());
        found
    }

    /// The words of a call that is given a command.
    pub fn words(&self, call: Node<'t>) -> Vec<Word> {
        self.listed(&arguments(call))
    }

    pub fn listed(&self, given: &[Node<'t>]) -> Vec<Word> {
        self.listed_at(given, DEPTH)
    }

    /// The words of an argument list: one argument may be the whole list, several are a word each.
    fn listed_at(&self, given: &[Node<'t>], depth: usize) -> Vec<Word> {
        match given {
            [only] => self.list(*only, depth),
            several => several.iter().map(|word| self.word(*word, depth)).collect(),
        }
    }

    fn is_parameter(&self, used: Node<'t>) -> bool {
        let name = self.file.text_of(used);
        parameters(self.around(used))
            .into_iter()
            .any(|parameter| parameter_name(self.file, parameter) == name)
    }

    fn word(&self, node: Node<'t>, depth: usize) -> Word {
        if let Some(text) = literal_text(self.file, node) {
            return Word::Known(text);
        }
        if is_current_folder(self.file.text_of(node)) {
            return Word::Known(".".to_string());
        }
        if node.kind() != "identifier" || depth == 0 {
            return Word::Unknown;
        }
        if self.is_parameter(node) {
            return Word::Parameter(self.file.text_of(node).to_string());
        }
        if let Some(list) = self.looped(node) {
            return self.elements(list, depth - 1);
        }
        let value = self
            .declarator(node)
            .and_then(|declared| declared.child_by_field_name("value"));
        value.map_or(Word::Unknown, |value| self.word(unwrap(value), depth - 1))
    }

    /// The list a loop goes over, when a name is the loop's variable.
    fn looped(&self, used: Node<'t>) -> Option<Node<'t>> {
        let mut at = ancestor(used, LOOPS);
        while let Some(outer) = at.filter(|outer| outer.kind() != "lambda_expression") {
            if outer
                .child_by_field_name("name")
                .is_some_and(|name| self.file.text_of(name) == self.file.text_of(used))
            {
                return outer.child_by_field_name("value").map(unwrap);
            }
            at = ancestor(outer, LOOPS);
        }
        None
    }

    fn elements(&self, list: Node<'t>, depth: usize) -> Word {
        let several = match list.kind() {
            "identifier" if depth > 0 && !self.is_parameter(list) => {
                let value = self
                    .declarator(list)
                    .and_then(|declared| declared.child_by_field_name("value"));
                return value.map_or(Word::Unknown, |value| self.elements(unwrap(value), depth - 1));
            }
            "array_creation_expression" => list.child_by_field_name("value").map(named_children),
            "array_initializer" => Some(named_children(list)),
            "method_invocation" if HOLDING.contains(&call_name(self.file, list)) => Some(arguments(list)),
            _ => None,
        };
        let Some(several) = several.filter(|_| depth > 0) else {
            return Word::Unknown;
        };
        let elements = several.into_iter().filter(|each| !each.kind().ends_with("comment"));
        Word::Any(elements.map(|each| self.list(unwrap(each), depth - 1)).collect())
    }

    pub fn list(&self, node: Node<'t>, depth: usize) -> Vec<Word> {
        if depth == 0 {
            return vec![Word::Unknown];
        }
        match node.kind() {
            "array_creation_expression" => {
                let value = node.child_by_field_name("value");
                value.map_or(vec![Word::Unknown], |value| self.list(value, depth))
            }
            "array_initializer" => {
                let parts = named_children(node)
                    .into_iter()
                    .filter(|part| !part.kind().ends_with("comment"));
                parts.map(|part| self.word(unwrap(part), depth)).collect()
            }
            "object_creation_expression" => match arguments(node)[..] {
                [] => Vec::new(),
                [only] if only.kind() != "decimal_integer_literal" => self.list(only, depth - 1),
                _ => Vec::new(),
            },
            "method_invocation" => self.called(node, depth),
            "identifier" if !self.is_parameter(node) && self.looped(node).is_none() => self.collected(node, depth),
            _ => vec![self.word(node, depth)],
        }
    }

    fn called(&self, call: Node<'t>, depth: usize) -> Vec<Word> {
        let given = arguments(call);
        match (call_name(self.file, call), call.child_by_field_name("object")) {
            ("concat", _) => given.iter().flat_map(|part| self.list(*part, depth - 1)).collect(),
            (name, _) if HOLDING.contains(&name) && !given.is_empty() => self.listed_at(&given, depth - 1),
            ("of", _) => Vec::new(),
            (name, Some(object)) if PASSING.contains(&name) => self.list(unwrap(object), depth - 1),
            _ => vec![Word::Unknown],
        }
    }

    /// The words of a variable: those it starts with, then those the same method adds before the use.
    fn collected(&self, used: Node<'t>, depth: usize) -> Vec<Word> {
        let Some(declared) = self.declarator(used) else {
            return vec![Word::Unknown];
        };
        let start = declared.child_by_field_name("value").map(unwrap);
        if start.is_some_and(|value| {
            value.kind() == "array_creation_expression" && value.child_by_field_name("value").is_none()
        }) {
            return self.filled_array(used, depth);
        }
        let mut words = start.map_or(vec![Word::Unknown], |value| self.list(value, depth - 1));
        if is_field(declared) {
            return words;
        }
        let name = self.file.text_of(used);
        for call in self.calls_on(name, self.around(used)) {
            if call.start_byte() < declared.start_byte() || call.start_byte() > used.start_byte() {
                continue;
            }
            match (call_name(self.file, call), &arguments(call)[..]) {
                ("add", [word]) => words.push(self.word(*word, depth - 1)),
                ("addAll", [more]) => words.extend(self.list(*more, depth - 1)),
                ("add" | "addAll" | "addFirst" | "remove" | "set" | "clear", _) => return vec![Word::Unknown],
                _ => {}
            }
        }
        for call in self.calls.get("addAll").into_iter().flatten() {
            let given = arguments(*call);
            let into = given.first().is_some_and(|first| self.file.text_of(*first) == name);
            let between = (declared.end_byte()..used.start_byte()).contains(&call.start_byte());
            if into && between && given.len() > 1 {
                words.extend(self.listed_at(&given[1..], depth - 1));
            }
        }
        words
    }

    /// The words of an array made empty: `command[0] = "git"`, then the rest copied into it.
    fn filled_array(&self, used: Node<'t>, depth: usize) -> Vec<Word> {
        let name = self.file.text_of(used);
        let mut words = Vec::new();
        walk(self.around(used), |node| {
            if node.kind() != "assignment_expression" || node.start_byte() > used.start_byte() {
                return;
            }
            let slot = node
                .child_by_field_name("left")
                .map(|left| self.file.text_of(left))
                .unwrap_or_default();
            if slot == format!("{name}[{}]", words.len()) {
                let value = node.child_by_field_name("right").map(unwrap);
                words.push(value.map_or(Word::Unknown, |value| self.word(value, depth - 1)));
            }
        });
        let copied = self
            .calls
            .get("arraycopy")
            .into_iter()
            .flatten()
            .find_map(|call| match arguments(*call)[..] {
                [from, start, into, ..] if self.file.text_of(into) == name && self.file.text_of(start) == "0" => {
                    (self.around(*call) == self.around(used)).then_some(from)
                }
                _ => None,
            });
        words.extend(copied.map_or(vec![Word::Unknown], |from| self.list(from, depth - 1)));
        words
    }
}

fn is_field(declarator: Node) -> bool {
    declarator
        .parent()
        .is_some_and(|holder| holder.kind() == "field_declaration")
}
