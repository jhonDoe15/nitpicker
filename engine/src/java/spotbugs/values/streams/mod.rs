//! EOS_BAD_END_OF_STREAM_CHECK (FindBadEndOfStreamCheck): the result of a `read` of a `FileInputStream` or a
//! `FileReader` is cast to `byte` or `char` and then compared with the value that marks the end of the stream.
//!
//! As measured, the call is a `read` the compiled code makes on `FileInputStream` or `FileReader`, or on a subclass
//! of `FileInputStream` that does not declare that `read` itself. The cast value counts while it is still on the
//! stack (also through `(int)` casts and unary `+`), or, when the `read` result was first kept in a variable,
//! wherever the cast value goes as long as that first variable is not written again further down the code. A cast
//! value kept in a variable straight from the call does not count. The comparison is `==` or `!=` with -1, or `< 0`
//! / `>= 0` with a literal 0, also written `0 > x` / `0 <= x` (but not `0 < x`, `0 >= x` or a variable holding 0).
//! One finding per compiled method, on the first.
//!
//! The first variable counts as not written only on the paths that reach the comparison: where paths meet, a write
//! on any of them ends it (as for a cast value, which has to be the same on all of them), and a write on a path
//! that returns or leaves the loop before the comparison does not. Initializer code is part of each compiled
//! constructor that does not start with `this(...)`, in source order before the constructor's own code; static
//! initializer blocks and static field initializers make the class's static initializer.
mod tests;
use super::super::{Context, compare, folds, names, place, statements};
use crate::engine::source::{children, named_children, parent, walk};
use crate::java::flow::cfg::{self, Exit, unwrap};
use crate::java::helpers::calls_this_first;
use crate::java::types::expr::Binding;
use std::collections::{HashMap, HashSet};
use tests::{read_call, tested};
use tree_sitter::Node;

pub const PATTERN: &str = "EOS_BAD_END_OF_STREAM_CHECK";

pub(super) const STREAM: &str = "java.io.FileInputStream";
pub(super) const READER: &str = "java.io.FileReader";
const BODIES: &[&str] = &[
    "method_declaration",
    "compact_constructor_declaration",
    "lambda_expression",
];

#[derive(Clone, PartialEq)]
pub(super) enum Value {
    /// The result of a `read`; `home` is the first variable it was kept in.
    Read {
        home: Option<String>,
        call: String,
    },
    Cast {
        home: Option<String>,
        call: String,
        kind: &'static str,
    },
    /// `fixed` for a constant javac folds, which it can compare with zero by itself.
    Number {
        value: i64,
        fixed: bool,
    },
    Other,
}

/// What is known per local, and, under a key that starts with NUL, which first variables (none for a cast value
/// still on the stack) a cast value was made from and that have not been written since, on every path so far.
type State = HashMap<String, Value>;

/// The key for `home` among the entries of a `State`.
fn counted(home: Option<&str>) -> String {
    format!("\0{}", home.unwrap_or_default())
}

/// The comparison, and the homes counted when the code gets to it.
type Event<'t> = Node<'t>;

fn homes(state: &State) -> HashSet<Option<String>> {
    state
        .keys()
        .filter_map(|key| key.strip_prefix('\0'))
        .map(|name| (!name.is_empty()).then(|| name.to_string()))
        .collect()
}

fn meet(a: &State, b: &State) -> State {
    a.iter()
        .filter(|(name, value)| b.get(*name) == Some(*value))
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect()
}

fn kept(value: Value, name: &str) -> Value {
    match value {
        Value::Read { home: None, call } => Value::Read {
            home: Some(name.to_string()),
            call,
        },
        Value::Cast { home: None, call, kind } => Value::Cast {
            home: Some(name.to_string()),
            call,
            kind,
        },
        other => other,
    }
}

/// Where javac puts a node's code: in source order, after its operands, with a `for` update after the body.
/// Where a comparison runs: a `for` loop's update runs after its body. What each node climbed through found is kept
/// in `loops`, so the nodes of a long expression do not each climb to the root.
fn order(node: Node, loops: &mut HashMap<usize, Option<usize>>) -> (usize, usize) {
    let mut climbed = Vec::new();
    let mut inner = node;
    let mut found = None;
    loop {
        if let Some(known) = loops.get(&inner.id()) {
            found = *known;
            break;
        }
        let Some(at) = parent(inner) else { break };
        climbed.push(inner.id());
        let update = at.kind() == "for_statement"
            && at
                .children_by_field_name("update", &mut at.walk())
                .any(|step| step.id() == inner.id());
        if let Some(body) = at.child_by_field_name("body").filter(|_| update) {
            found = Some(body.end_byte());
            break;
        }
        inner = at;
    }
    for id in climbed {
        loops.insert(id, found);
    }
    match found {
        Some(end) => (end, node.end_byte()),
        None => (node.end_byte(), 0),
    }
}

struct Walk<'c, 'a, 't> {
    context: &'c Context<'a>,
    locals: HashSet<String>,
    values: HashMap<usize, Value>,
    events: Vec<((usize, usize), Event<'t>, HashSet<Option<String>>)>,
    loops: HashMap<usize, Option<usize>>,
}

impl<'t> Walk<'_, '_, 't> {
    fn value(&self, node: Node) -> Value {
        self.values.get(&unwrap(node).id()).cloned().unwrap_or(Value::Other)
    }

    fn local(&self, node: Node) -> Option<String> {
        let name = self.context.text(node);
        let bound = matches!(self.context.resolver.binding(node, name), Some(Binding::Local(_)));
        (node.kind() == "identifier" && bound && self.locals.contains(name)).then(|| name.to_string())
    }

    fn store(name: String, value: Value, state: &mut State) {
        state.remove(&counted(Some(&name)));
        state.insert(name.clone(), kept(value, &name));
    }

    /// What is known at the start of each block that can run, or nothing when that takes too long.
    fn settle(&mut self, graph: &cfg::Cfg<'t>) -> Option<Vec<Option<State>>> {
        let mut entries: Vec<Option<State>> = vec![None; graph.blocks.len()];
        entries[0] = Some(State::new());
        let mut open = vec![0];
        let mut budget = graph.blocks.len() * 40 + 100;
        while let Some(at) = open.pop() {
            budget = budget.saturating_sub(1);
            if budget == 0 {
                return None;
            }
            let block = &graph.blocks[at];
            let start = entries[at].clone().unwrap_or_default();
            let mut state = start.clone();
            for step in &block.steps {
                self.step(*step, &mut state);
            }
            for to in successors(block) {
                let handler = block.catches.iter().flatten().any(|catch| catch.block == to);
                let given = if handler { meet(&start, &state) } else { state.clone() };
                let merged = match &entries[to] {
                    None => given,
                    Some(old) => meet(old, &given),
                };
                if entries[to].as_ref() != Some(&merged) {
                    entries[to] = Some(merged);
                    open.push(to);
                }
            }
        }
        Some(entries)
    }

    fn step(&mut self, node: Node<'t>, state: &mut State) {
        let context = self.context;
        let value = match node.kind() {
            "identifier" => match self.local(node) {
                Some(name) => state.get(&name).cloned().unwrap_or(Value::Other),
                None => folds::number(context, node).map_or(Value::Other, |value| Value::Number { value, fixed: true }),
            },
            "unary_expression"
                if node
                    .child_by_field_name("operator")
                    .is_some_and(|operator| operator.kind() == "+") =>
            {
                node.child_by_field_name("operand")
                    .map_or(Value::Other, |operand| self.value(operand))
            }
            "parenthesized_expression" => named_children(node)
                .into_iter()
                .find(|part| !part.kind().ends_with("comment"))
                .map_or(Value::Other, |inner| self.value(inner)),
            "cast_expression" => self.cast(node, state),
            "method_invocation" => {
                read_call(context, node).map_or(Value::Other, |call| Value::Read { home: None, call })
            }
            "ternary_expression" => {
                let arms = [
                    node.child_by_field_name("consequence"),
                    node.child_by_field_name("alternative"),
                ]
                .map(|arm| arm.map(|arm| self.value(arm)));
                match arms {
                    [Some(a), Some(b)] if a == b => a,
                    _ => Value::Other,
                }
            }
            "assignment_expression" => {
                let left = node.child_by_field_name("left").and_then(|left| self.local(left));
                let simple = node
                    .child_by_field_name("operator")
                    .is_some_and(|operator| context.text(operator) == "=");
                let right = node
                    .child_by_field_name("right")
                    .map_or(Value::Other, |right| self.value(right));
                if let Some(name) = left {
                    Self::store(name, if simple { right.clone() } else { Value::Other }, state);
                }
                if simple { right } else { Value::Other }
            }
            "update_expression" => {
                if let Some(name) = named_children(node).into_iter().find_map(|part| self.local(part)) {
                    Self::store(name, Value::Other, state);
                }
                Value::Other
            }
            "variable_declarator" => {
                let Some(name) = node
                    .child_by_field_name("name")
                    .map(|name| context.text(name).to_string())
                else {
                    return;
                };
                let constant = parent(node).is_some_and(|declaration| context.text(declaration).starts_with("final"));
                match node.child_by_field_name("value").map(|value| self.value(value)) {
                    Some(Value::Number { value, .. }) => {
                        Self::store(name, Value::Number { value, fixed: constant }, state);
                    }
                    Some(value) => Self::store(name, value, state),
                    None => {
                        state.remove(&name);
                    }
                }
                Value::Other
            }
            "binary_expression" => {
                self.events.push((order(node, &mut self.loops), node, homes(state)));
                folds::number(context, node).map_or(Value::Other, |value| Value::Number { value, fixed: true })
            }
            _ => folds::number(context, node).map_or(Value::Other, |value| Value::Number { value, fixed: true }),
        };
        self.values.insert(node.id(), value);
    }

    fn cast(&mut self, node: Node<'t>, state: &mut State) -> Value {
        let kind = node
            .child_by_field_name("type")
            .map_or_default(|kind| self.context.text(kind));
        let inner = node
            .child_by_field_name("value")
            .map_or(Value::Other, |value| self.value(value));
        match (kind, inner) {
            ("byte" | "char", Value::Read { home, call }) => {
                state.insert(counted(home.as_deref()), Value::Other);
                Value::Cast {
                    home,
                    call,
                    kind: if kind == "byte" { "byte" } else { "char" },
                }
            }
            ("int", kept @ (Value::Cast { .. } | Value::Read { .. })) => kept,
            ("byte" | "char" | "short" | "int", Value::Number { value, fixed }) => {
                let value = match kind {
                    "byte" => i64::from(value as i8),
                    "char" => i64::from(value as u16),
                    "short" => i64::from(value as i16),
                    _ => i64::from(value as i32),
                };
                Value::Number { value, fixed }
            }
            _ => Value::Other,
        }
    }
}

fn successors(block: &cfg::Block) -> Vec<usize> {
    let mut next = match &block.exit {
        Exit::End => Vec::new(),
        Exit::Jump(to) => vec![*to],
        Exit::Branch(_, yes, no) => vec![*yes, *no],
        Exit::Any(all) => all.clone(),
    };
    next.extend(block.catches.iter().flatten().map(|catch| catch.block));
    next
}

/// The first comparison, in javac's order, of a cast value that was read from a stream and counted, with what
/// the finding names.
struct Hit<'a> {
    comparison: Node<'a>,
    call: String,
    kind: &'static str,
    constant: i64,
}

fn check<'a>(context: &Context<'a>, declaration: Node<'a>, body: Node<'a>) -> Option<Hit<'a>> {
    let graph = cfg::build(context.file, body, &|_| Vec::new());
    let mut run = Walk {
        context,
        locals: declared_in(context, declaration),
        values: HashMap::new(),
        events: Vec::new(),
        loops: HashMap::new(),
    };
    let entries = run.settle(&graph)?;
    run.events.clear();
    run.values.clear();
    for (at, entry) in entries.into_iter().enumerate() {
        let Some(mut state) = entry else { continue };
        for step in &graph.blocks[at].steps {
            run.step(*step, &mut state);
        }
    }
    run.events.sort_by_key(|(key, _, _)| *key);
    run.events.iter().find_map(|(_, comparison, active)| {
        let (constant, call, kind) = tested(context, *comparison, &run.values, active)?;
        Some(Hit {
            comparison: *comparison,
            call,
            kind,
            constant,
        })
    })
}

/// The names of the locals and parameters of a method.
fn declared_in(context: &Context, declaration: Node) -> HashSet<String> {
    let mut locals = HashSet::new();
    walk(declaration, |node| {
        if matches!(
            node.kind(),
            "variable_declarator" | "formal_parameter" | "catch_formal_parameter" | "spread_parameter"
        ) {
            locals.extend(
                node.child_by_field_name("name")
                    .map(|name| context.text(name).to_string()),
            );
        }
    });
    locals
}

/// One finding for the compiled method `label`, at the first hit of its pieces of code.
fn report<'a>(context: &Context<'a>, label: String, hit: Option<Hit<'a>>) {
    let Some(Hit {
        comparison,
        call,
        kind,
        constant,
    }) = hit
    else {
        return;
    };
    let message =
        format!("The return value of {call} in method {label} is converted to {kind} before comparison to {constant}.");
    let symbol = format!("{}|{}@{call}", place::function(&call), context.resolver.scope.package);
    let listed = vec![call.clone(), label, kind.to_string(), constant.to_string()];
    context.report_listed(
        PATTERN,
        comparison,
        compare::lines::line(context, comparison),
        message,
        symbol,
        2,
        listed,
    );
}

/// The code a member adds to the constructors (`fixed` false) or to the static initializer: an initializer block,
/// or the value of each field it declares.
fn pieces(member: Node<'_>, fixed: bool) -> Vec<Node<'_>> {
    match member.kind() {
        "block" if !fixed => vec![member],
        "static_initializer" if fixed => children(member)
            .into_iter()
            .filter(|part| part.kind() == "block")
            .collect(),
        "field_declaration" if crate::java::helpers::has_modifier(member, "static") == fixed => children(member)
            .into_iter()
            .filter(|part| part.kind() == "variable_declarator")
            .filter_map(|part| part.child_by_field_name("value"))
            .collect(),
        _ => Vec::new(),
    }
}

/// The constructors of a class, and its static initializer, with the initializer code javac copies into them.
fn constructors<'a>(context: &Context<'a>, class: Node<'a>) {
    let anonymous = matches!(class.kind(), "object_creation_expression" | "enum_constant");
    if !(anonymous
        || matches!(
            class.kind(),
            "class_declaration" | "enum_declaration" | "record_declaration"
        ))
    {
        return;
    }
    let Some(own) = context.resolver.scope.names.get(&class.id()) else {
        return;
    };
    let Some(body) = class
        .child_by_field_name("body")
        .or_else(|| children(class).into_iter().find(|part| part.kind() == "class_body"))
    else {
        return;
    };
    let members = place::members(body);
    let initializers: Vec<Node> = members.iter().flat_map(|member| pieces(*member, false)).collect();
    let statics: Vec<Node> = members.iter().flat_map(|member| pieces(*member, true)).collect();
    let mut found: Vec<Option<Node>> = members
        .iter()
        .copied()
        .filter(|member| member.kind() == "constructor_declaration")
        .map(Some)
        .collect();
    if found.is_empty() && !initializers.is_empty() {
        found.push(None);
    }
    for constructor in found {
        let label = if anonymous {
            Some(names::anonymous(context, own, class))
        } else {
            statements::member_label(context, own, class, constructor.unwrap_or(class))
        };
        let own_code =
            constructor.and_then(|constructor| constructor.child_by_field_name("body").map(|body| (constructor, body)));
        let before = constructor.is_none_or(|constructor| !calls_this_first(constructor));
        let first = before
            .then_some(&initializers)
            .into_iter()
            .flatten()
            .find_map(|piece| check(context, *piece, *piece));
        let hit = first.or_else(|| {
            own_code
                .filter(|(_, body)| !children(*body).is_empty())
                .and_then(|(constructor, body)| check(context, constructor, body))
        });
        if let Some(label) = label {
            report(context, label, hit);
        }
    }
    if !statics.is_empty() {
        let binary = names::binary(context, own);
        let simple = binary.rsplit(['.', '$']).next().unwrap_or(&binary).to_string();
        let hit = statics.iter().find_map(|piece| check(context, *piece, *piece));
        report(context, format!("{binary}.<static initializer for {simple}>()"), hit);
    }
}

pub fn streams<'a>(context: &Context<'a>, root: Node<'a>, declared: &[Node<'a>]) {
    if !context.wants(&[PATTERN]) {
        return;
    }
    let mut found = Vec::new();
    walk(root, |node| {
        if BODIES.contains(&node.kind()) {
            found.extend(
                node.child_by_field_name("body")
                    .filter(|body| matches!(body.kind(), "block" | "constructor_body"))
                    .map(|body| (node, body)),
            );
        }
    });
    for (declaration, body) in found {
        if children(body).is_empty() {
            continue;
        }
        let hit = check(context, declaration, body);
        if hit.is_some() {
            let Some(label) = names::around(context, body) else {
                continue;
            };
            report(context, label, hit);
        }
    }
    for class in declared {
        constructors(context, *class);
    }
}
