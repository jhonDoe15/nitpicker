//! IL_INFINITE_LOOP (InfiniteLoop), measured on test code: a loop with one test, of local variables and constants only,
//! none of which the loop changes, and no other way out. Priority 1, on the line of the test.
//! - The test compares two locals or a local and a known number (`value`), or is a `boolean` local. Of tests joined by
//!   `||` only the last counts. A test with `&&`, a call, an unknown field or arithmetic on a variable is not judged, nor
//!   one on a `long`, `float` or `double` variable or an `int` widened to one.
//! - In a loop inside another loop, not a `do`, only a test of locals with known values counts.
//! - A `while (true)` whose last statement is `if (test) break;` (or `return;`) counts, and one that ends in
//!   `if (test) continue; break;`.
//! - Another way out is a `return`, `throw` or `break` outside a `catch`. A loop with a `synchronized` statement, an
//!   `assert`, a `finally` or a resource inside is skipped.
//! - SpotBugs is silent when the method stores into no local before the test.
//!
//! With hardening a way out in a `catch` counts too: `while (running) { try { .. } catch (E e) { return; } }` ends.
pub mod jumps;
pub mod recursion;
pub mod spin;

use super::super::dumb::numbers::source::{Source, source};
use super::super::dumb::numbers::values::{folded, local, local_value, operator, primitive};
use super::super::{Context, hardened, place};
use super::value::value;
use super::{Method, Single, side};
use jumps::{inside, leaves};
use crate::engine::source::{named_children, parent};
use crate::java::types::completion::{completes, literal_truth};
use crate::java::types::expr::unwrap;
use crate::java::types::model::Type;
use tree_sitter::Node;

pub const PATTERN: &str = "IL_INFINITE_LOOP";

/// A loop's one test, and whether javac closes the loop with a plain jump back to it.
struct Tested<'a> {
    test: Node<'a>,
    plain: bool,
}

fn statements(body: Node<'_>) -> Vec<Node<'_>> {
    if body.kind() == "block" {
        named_children(body)
            .into_iter()
            .filter(|part| !part.kind().ends_with("comment"))
            .collect()
    } else {
        vec![body]
    }
}

/// The only statement of a branch.
fn only(branch: Node<'_>) -> Option<Node<'_>> {
    match statements(branch)[..] {
        [one] if one.kind() == "block" => only(one),
        [one] => Some(one),
        _ => None,
    }
}

/// The only statement of an `if` without an `else`.
fn branch(node: Node<'_>) -> Option<Node<'_>> {
    (node.kind() == "if_statement" && node.child_by_field_name("alternative").is_none())
        .then(|| only(node.child_by_field_name("consequence")?))
        .flatten()
}

/// The test at the end of a loop without a condition, and the statements that make it.
fn last(body: Node<'_>) -> Option<(Node<'_>, Vec<Node<'_>>)> {
    let parts = statements(body);
    if let [.., check, end] = parts[..]
        && end.kind() == "break_statement"
        && branch(check).is_some_and(|only| only.kind() == "continue_statement")
    {
        return Some((side_condition(check)?, vec![check, end]));
    }
    let check = *parts.last()?;
    let out = branch(check)?;
    let leaves = match out.kind() {
        "break_statement" => true,
        "return_statement" => named_children(out).is_empty(),
        _ => false,
    };
    leaves.then(|| Some((side_condition(check)?, vec![check]))).flatten()
}

fn side_condition(node: Node<'_>) -> Option<Node<'_>> {
    node.child_by_field_name("condition").map(unwrap)
}

fn tested<'a>(looped: Node<'a>) -> Option<(Tested<'a>, Vec<Node<'a>>)> {
    let body = looped.child_by_field_name("body")?;
    let condition = side_condition(looped).filter(|test| literal_truth(*test) != Some(true));
    match (looped.kind(), condition) {
        ("do_statement", Some(test)) => Some((Tested { test, plain: false }, Vec::new())),
        ("while_statement" | "for_statement", Some(test)) => Some((Tested { test, plain: true }, Vec::new())),
        ("while_statement", None) => last(body).map(|(test, parts)| (Tested { test, plain: false }, parts)),
        ("for_statement", None) if looped.child_by_field_name("update").is_none() => {
            last(body).map(|(test, parts)| (Tested { test, plain: false }, parts))
        }
        _ => None,
    }
}

/// An operand past parentheses and casts that keep it an `int` to the JVM.
fn plain<'a>(context: &Context, node: Node<'a>) -> Node<'a> {
    let mut node = unwrap(node);
    while node.kind() == "cast_expression" {
        let Some(value) = side(node, "value") else { break };
        let small = |node| {
            matches!(
                primitive(context, node),
                Some("int" | "short" | "char" | "byte" | "boolean")
            )
        };
        if !small(node) || !small(value) {
            break;
        }
        node = value;
    }
    node
}

/// The names of the locals an expression reads, when it reads nothing else.
fn locals<'m, 'a>(method: &Method<'m, 'a>, node: Node<'a>) -> Option<Vec<&'m str>> {
    let context = method.context;
    let mut names = Vec::new();
    let mut plain = true;
    inside(node, &mut |part| {
        match part.kind() {
            "identifier" if local(context, part) => names.push(context.text(part)),
            "identifier" | "field_access" => plain &= fixed(method, part),
            "method_invocation"
            | "object_creation_expression"
            | "array_access"
            | "assignment_expression"
            | "update_expression"
            | "ternary_expression"
            | "instanceof_expression"
            | "lambda_expression" => plain = false,
            _ => {}
        }
        part.kind() != "field_access"
    });
    plain.then_some(names)
}

/// Whether SpotBugs knows the value of an expression that is not a local.
fn fixed<'a>(method: &Method<'_, 'a>, node: Node<'a>) -> bool {
    let context = method.context;
    folded(context, node).is_some()
        || context.resolver.constant_string(node).is_some()
        || !local(context, node) && value(method, node).is_some()
}

enum Operand {
    Variable(String),
    Constant,
}

fn operand<'a>(method: &Method<'_, 'a>, node: Node<'a>, held: bool) -> Option<Operand> {
    let context = method.context;
    let node = plain(context, node);
    if node.kind() == "null_literal" || fixed(method, node) {
        return Some(Operand::Constant);
    }
    if held && value(method, node).is_some() {
        return Some(Operand::Constant);
    }
    if !local(context, node) || matches!(primitive(context, node), Some("long" | "float" | "double")) {
        return None;
    }
    if held && local_value(context, node).is_some_and(|value| literal_truth(value).is_some()) {
        return Some(Operand::Constant);
    }
    let name = match source(context, node, 0) {
        Source::Local(name) => name,
        _ => context.text(node).to_string(),
    };
    Some(Operand::Variable(name))
}

fn floats(context: &Context, node: Node) -> bool {
    matches!(context.resolver.type_of(node), Some(Type::Primitive("float" | "double")))
}

/// The test that ends a loop: of `a || b` the last one, as each before it goes on with the loop.
fn ending<'a>(context: &Context, test: Node<'a>) -> Node<'a> {
    let (mut at, mut turned) = (unwrap(test), false);
    loop {
        let next = match (at.kind(), operator(context, at)) {
            ("unary_expression", "!") => {
                turned = !turned;
                side(at, "operand")
            }
            ("binary_expression", "||") if !turned => side(at, "right"),
            ("binary_expression", "&&") if turned => side(at, "right"),
            _ => None,
        };
        match next {
            Some(next) => at = next,
            None => return at,
        }
    }
}

/// The variable the finding names, when the test is one SpotBugs judges.
fn judged<'a>(method: &Method<'_, 'a>, tested: &Tested<'a>) -> Option<Option<String>> {
    let context = method.context;
    let test = tested.test;
    let sides = if test.kind() == "binary_expression" {
        if !matches!(operator(context, test), "==" | "!=" | "<" | "<=" | ">" | ">=") {
            return None;
        }
        let sides = vec![side(test, "left")?, side(test, "right")?];
        let wide = |part: &Node| matches!(primitive(context, *part), Some("long")) || floats(context, *part);
        if sides.iter().any(wide) && !sides.iter().all(|part| wide(part) || fixed(method, *part)) {
            return None;
        }
        sides
    } else {
        vec![test]
    };
    let mut named = None;
    for part in sides {
        if let Operand::Variable(name) = operand(method, part, tested.plain)? {
            named = named.or(Some(name));
        }
    }
    Some(named)
}

/// Whether the loop holds a statement whose code ends it another way.
fn unusual(context: &Context, body: Node, around: Node) -> bool {
    let mut found = false;
    inside(body, &mut |node| {
        found |= matches!(
            node.kind(),
            "synchronized_statement" | "assert_statement" | "finally_clause" | "try_with_resources_statement"
        );
        !found
    });
    found || !completes(context.resolver, body) && !jumps::goes_on(context, body, around)
}

pub fn check<'a>(method: &Method<'_, 'a>, node: Node<'a>) -> Option<Single<'a>> {
    let (context, label) = (method.context, method.label);
    if !jumps::is_loop(node) {
        return None;
    }
    let (mut tested, ends) = tested(node)?;
    let line = context.line(tested.test);
    let straight = context.line(node) == line;
    tested.test = ending(context, tested.test);
    let read = locals(method, tested.test).filter(|names| !names.is_empty())?;
    let body = node.child_by_field_name("body")?;
    let stored = |part: Node| method.stores.iter().any(|(at, name)| contains(part, *at) && read.contains(name));
    let first = tested.test.start_byte();
    if stored(node) && (stored(body) || node.child_by_field_name("update").is_some_and(stored) || stored(tested.test))
        || !method.stores.iter().any(|(at, _)| at.start_byte() < first)
        || context.resolver.constant_boolean(tested.test).is_some()
    {
        return None;
    }
    let parts = if ends.is_empty() { vec![body] } else { statements(body) };
    let kept: Vec<Node> = parts.into_iter().filter(|part| !ends.contains(part)).collect();
    if kept
        .iter()
        .any(|part| leaves(context, *part, node, hardened()) || unusual(context, *part, node))
    {
        return None;
    }
    if node.kind() == "while_statement" && tested.plain && !straight {
        return None;
    }
    let named = judged(method, &tested)?;
    let nested = std::iter::successors(parent(node), |at| parent(*at)).any(jumps::is_loop);
    if nested && tested.plain && named.is_some() {
        return None;
    }
    Some(Single {
        pattern: PATTERN,
        line,
        node,
        priority: 1,
        message: format!("There is an apparent infinite loop in {label}"),
        place: named.map_or_else(|| place::function(label), |name| place::variable(label, &name)),
        arguments: vec![label.to_string()],
    })
}

fn contains(outer: Node, inner: Node) -> bool {
    outer.start_byte() <= inner.start_byte() && inner.end_byte() <= outer.end_byte()
}

/// The locals the code stores into, each with the node that stores: declarations with a value, assignments, `++` and
/// `--`, loop variables, resources, patterns and caught exceptions.
pub fn stores<'c, 'a>(context: &'c Context<'a>, nodes: &[Node<'a>]) -> Vec<(Node<'a>, &'c str)> {
    let mut found = Vec::new();
    for node in nodes {
        let target = match node.kind() {
            "variable_declarator" if node.child_by_field_name("value").is_some() => {
                let field = parent(*node).is_some_and(|around| around.kind() == "field_declaration");
                (!field).then(|| node.child_by_field_name("name")).flatten()
            }
            "assignment_expression" => side(*node, "left").filter(|target| local(context, *target)),
            "update_expression" => named_children(*node)
                .into_iter()
                .map(unwrap)
                .find(|target| local(context, *target)),
            "enhanced_for_statement" | "resource" | "catch_formal_parameter" | "instanceof_expression" => {
                node.child_by_field_name("name")
            }
            _ => None,
        };
        found.extend(target.map(|target| (*node, context.text(target))));
    }
    found
}
