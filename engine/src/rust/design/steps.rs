use super::{Callable, Design, Type};
use crate::engine::source::{SourceFile, ancestor, named_children, parent, unparenthesized, walk};
use crate::rust::typed::{Method, Opened, Project, Shape, Values, first, in_test};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};
use tree_sitter::Node;

const FEWEST: usize = 3;
const OPENS: &[&str] = &["unwrap", "expect"];
const LEAVES: &[&str] = &[
    "return_expression",
    "break_expression",
    "continue_expression",
    "try_expression",
];
const LEAVES_IN_MACROS: &[&str] = &["return", "break", "continue", "?"];
const MACROS_THAT_STAY: &[&str] = &[
    "print",
    "println",
    "eprint",
    "eprintln",
    "write",
    "writeln",
    "format",
    "dbg",
    "vec",
    "matches",
    "assert",
    "assert_eq",
    "assert_ne",
    "debug_assert",
    "debug_assert_eq",
    "debug_assert_ne",
    "trace",
    "debug",
    "info",
    "warn",
    "error",
    "log",
];
const QUOTED: &[&str] = &["string_literal", "raw_string_literal"];

#[derive(Serialize, Clone)]
pub struct Call {
    target: String,
    line: usize,
    receiver: String,
    run: String,
}

struct Step<'p> {
    owner: &'p Shape,
    method: &'p Method,
    line: usize,
}

struct Run<'p, 'f> {
    receiver: String,
    root: &'f str,
    steps: Vec<Step<'p>>,
}

struct Taken<'p, 'f> {
    receiver: String,
    root: &'f str,
    last: bool,
    step: Step<'p>,
}

#[derive(Default)]
struct Reading<'f> {
    leaves: bool,
    named: Vec<Node<'f>>,
    quoted: Vec<&'f str>,
}

struct Reader<'r, 'f> {
    file: &'f SourceFile,
    values: Values<'r, 'f>,
}

fn opened<'f>(file: &SourceFile, node: Node<'f>) -> Option<Node<'f>> {
    let node = unparenthesized(node);
    if matches!(node.kind(), "try_expression" | "await_expression") {
        return opened(file, first(node)?);
    }
    let function = node
        .child_by_field_name("function")
        .filter(|_| node.kind() == "call_expression")?;
    let name = function
        .child_by_field_name("field")
        .filter(|_| function.kind() == "field_expression")?;
    let inner = function
        .child_by_field_name("value")
        .filter(|_| OPENS.contains(&file.text_of(name)));
    inner.and_then(|inner| opened(file, inner)).or(Some(node))
}

fn root<'f>(file: &'f SourceFile, node: Node<'f>) -> Option<&'f str> {
    match node.kind() {
        "identifier" | "self" => Some(file.text_of(node)),
        "field_expression" => root(file, node.child_by_field_name("value")?),
        _ => None,
    }
}

impl<'r, 'f> Reader<'r, 'f> {
    fn taken(&self, statement: Node<'f>) -> Option<Taken<'r, 'f>> {
        let bare = statement.kind() == "expression_statement";
        let inside = if bare { first(statement)? } else { statement };
        let (value, last) = match inside.kind() {
            "let_declaration" => (inside.child_by_field_name("value")?, true),
            "return_expression" => (first(inside)?, true),
            _ => (inside, !bare),
        };
        let call = opened(self.file, value)?;
        if !last {
            return self.step(call, last);
        }
        std::iter::successors(Some(call), |outer| {
            let function = outer.child_by_field_name("function")?;
            opened(self.file, function.child_by_field_name("value")?)
        })
        .find_map(|call| self.step(call, last))
    }

    fn step(&self, call: Node<'f>, last: bool) -> Option<Taken<'r, 'f>> {
        let function = call.child_by_field_name("function")?;
        let on = unparenthesized(function.child_by_field_name("value")?);
        let root = root(self.file, on).filter(|_| on.kind() != "self")?;
        let held = self.values.of(on).filter(|held| self.values.project.holds(held))?;
        let name = self.file.text_of(function.child_by_field_name("field")?);
        let project = self.values.project;
        let method = project.method(&held.id, name).filter(|method| method.changes)?;
        if method.returns.as_ref().is_some_and(|returned| returned.id == held.id) {
            return None;
        }
        let step = Step {
            owner: project.shapes.get(&held.id)?,
            method,
            line: self.file.line(call),
        };
        Some(Taken {
            receiver: self.file.text_of(on).split_whitespace().collect(),
            root,
            last,
            step,
        })
    }

    fn uses(&self, root: Node<'f>, run: &Run) -> bool {
        let mut left = run.receiver.split('.').skip(1);
        let mut at = root;
        while let Some(outer) = parent(at).filter(|outer| outer.child_by_field_name("value") == Some(at)) {
            let called = parent(outer).is_some_and(|call| call.child_by_field_name("function") == Some(outer));
            let Some(field) = outer.child_by_field_name("field").filter(|_| !called) else {
                return true;
            };
            match left.next() {
                Some(name) if name != self.file.text_of(field) => return false,
                Some(_) => at = outer,
                None => return true,
            }
        }
        true
    }

    fn leaves(&self, node: Node<'f>) -> bool {
        match node.kind() {
            "attribute_item" => true,
            "macro_invocation" => {
                let name = node
                    .child_by_field_name("macro")
                    .map_or("", |name| self.file.text_of(name));
                !MACROS_THAT_STAY.contains(&name.rsplit("::").next().unwrap_or(name))
            }
            "token_tree" => {
                let mut cursor = node.walk();
                node.children(&mut cursor)
                    .any(|token| LEAVES_IN_MACROS.contains(&self.file.text_of(token)))
            }
            kind => LEAVES.contains(&kind),
        }
    }

    fn reading(&self, statement: Node<'f>) -> Reading<'f> {
        let mut found = Reading::default();
        walk(statement, |node| {
            let kind = node.kind();
            found.leaves |= self.leaves(node);
            if matches!(kind, "identifier" | "self") {
                found.named.push(node);
            } else if QUOTED.contains(&kind) && ancestor(node, &["token_tree"]).is_some() {
                found.quoted.push(self.file.text_of(node));
            }
        });
        found
    }

    fn breaks(&self, reading: &Reading<'f>, run: &Run) -> bool {
        let shown = |text: &&'f str| {
            let mut after = text.split('{').skip(1).filter_map(|part| part.strip_prefix(run.root));
            after.any(|rest| rest.starts_with(['}', ':']))
        };
        let named = |node: &Node<'f>| self.file.text_of(*node) == run.root && self.uses(*node, run);
        reading.leaves || reading.named.iter().any(named) || reading.quoted.iter().any(shown)
    }

    fn optional(&self, statement: Node<'f>, run: &Run) -> bool {
        let inside = if statement.kind() == "expression_statement" {
            first(statement)
        } else {
            Some(statement)
        };
        let inside = inside.filter(|inside| inside.kind() == "if_expression");
        let Some(inside) = inside.filter(|inside| inside.child_by_field_name("alternative").is_none()) else {
            return false;
        };
        let condition = inside.child_by_field_name("condition");
        let held = inside
            .child_by_field_name("consequence")
            .map(named_children)
            .unwrap_or_default();
        let steps: Vec<Node> = held
            .into_iter()
            .filter(|child| !child.kind().ends_with("comment"))
            .collect();
        let taken = |step: &Node<'f>| {
            let stays = matches!(step.kind(), "expression_statement" | "call_expression");
            self.taken(*step)
                .is_some_and(|taken| stays && taken.receiver == run.receiver)
        };
        condition.is_some_and(|condition| !self.breaks(&self.reading(condition), run))
            && !steps.is_empty()
            && steps.iter().all(taken)
    }

    fn runs(&self, block: Node<'f>) -> Vec<Run<'r, 'f>> {
        let (mut open, mut done): (Vec<Run>, Vec<Run>) = (Vec::new(), Vec::new());
        for statement in named_children(block) {
            let taken = self.taken(statement);
            let reading = self.reading(statement);
            let same = |run: &Run| taken.as_ref().is_some_and(|taken| taken.receiver == run.receiver);
            let (kept, ended): (Vec<Run>, Vec<Run>) = open
                .into_iter()
                .partition(|run| same(run) || !self.breaks(&reading, run) || self.optional(statement, run));
            open = kept;
            done.extend(ended);
            let Some(Taken {
                receiver,
                root,
                last,
                step,
            }) = taken
            else {
                continue;
            };
            let at = open.iter().position(|run| run.receiver == receiver).unwrap_or_else(|| {
                open.push(Run {
                    receiver,
                    root,
                    steps: Vec::new(),
                });
                open.len() - 1
            });
            open[at].steps.push(step);
            if last {
                done.push(open.remove(at));
            }
        }
        done.extend(open);
        done.retain(|run| run.steps.len() >= FEWEST);
        done
    }
}

fn target(step: &Step) -> String {
    format!("{}::{}", step.owner.id, step.method.name)
}

fn owned(shape: &Shape) -> Type {
    Type {
        id: shape.id.clone(),
        file: shape.file.clone(),
        name: shape.name.clone(),
        line: shape.line,
        kind: "class",
        exported: shape.exported,
        cases: Vec::new(),
    }
}

fn stepped(step: &Step) -> Callable {
    Callable {
        id: target(step),
        file: step.method.file.clone(),
        name: step.method.name.clone(),
        line: step.method.line,
        kind: "method",
        exported: step.method.exported,
        owner: Some(step.owner.id.clone()),
        calls: Vec::new(),
        decisions: Vec::new(),
    }
}

pub fn read(opened: &Opened, project: &Project) -> Design {
    let Opened { file, shown, model, .. } = opened;
    let reader = Reader {
        file,
        values: Values::new(file, model, project),
    };
    let mut callers: BTreeMap<usize, Callable> = BTreeMap::new();
    let mut found = Design::default();
    walk(file.tree.root_node(), |block| {
        if block.kind() != "block" {
            return;
        }
        let runs = reader.runs(block);
        let Some(function) = ancestor(block, &["function_item"]).filter(|_| !runs.is_empty()) else {
            return;
        };
        if in_test(file, block) {
            return;
        }
        let Some(caller) = super::callable(file, shown, function) else {
            return;
        };
        let caller = callers.entry(function.start_byte()).or_insert(caller);
        for (at, run) in runs.iter().enumerate() {
            let name = format!("{}:{at}", block.start_byte());
            for step in &run.steps {
                let (receiver, run) = (run.receiver.clone(), name.clone());
                caller.calls.push(Call {
                    target: target(step),
                    line: step.line,
                    receiver,
                    run,
                });
                found.types.push(owned(step.owner));
                found.callables.push(stepped(step));
            }
        }
    });
    found.callables.extend(callers.into_values());
    found
}

pub fn add(design: &mut Design, read: Vec<Design>) {
    let mut types: HashMap<String, usize> = HashMap::new();
    let mut callables: HashMap<String, usize> = HashMap::new();
    for (at, known) in design.types.iter().enumerate() {
        types.insert(known.id.clone(), at);
    }
    for (at, known) in design.callables.iter().enumerate() {
        callables.insert(known.id.clone(), at);
    }
    for found in read {
        for kind in found.types {
            types.entry(kind.id.clone()).or_insert_with(|| {
                design.types.push(kind);
                design.types.len() - 1
            });
        }
        for callable in found.callables {
            match callables.get(&callable.id) {
                Some(at) => design.callables[*at].calls.extend(callable.calls),
                None => {
                    callables.insert(callable.id.clone(), design.callables.len());
                    design.callables.push(callable);
                }
            }
        }
    }
}
