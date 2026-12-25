//! Conditions that say whether to answer at all: a flag that remembers that the answer was given, a flag that a listener
//! switches once the moment is over, and an option to pass a failure on.
use super::File;
use super::answers::{Answer, Channel, Weight, answer_of};
use super::branches::{Branch, Kind};
use super::conditions::{Conditions, bare, is_nullish, plain_text};
use crate::typescript::rules::handlers::walk::{is_function, named_member};
use crate::typescript::rules::support::nodes::is_identifier;
use crate::typescript::rules::support::scope::{Def, DefKind};
use crate::typescript::rules::support::view::Node;
use std::collections::HashSet;

/// Methods that call the function they get before they return.
pub const AT_ONCE: [&str; 9] = [
    "forEach", "map", "filter", "some", "every", "find", "reduce", "flatMap", "each",
];

/// Whether the block only runs while the variable holds something: `if (pending) { pending = null; done(); }`.
fn is_asked_by<'s>(file: &File<'_, '_, 's>, block: Node<'s>, variable: &Def<'s>) -> bool {
    let holder = block
        .parent()
        .filter(|parent| parent.is("IfStatement") && parent.node("consequent") == Some(block));
    holder.and_then(|holder| holder.node("test")).is_some_and(|test| {
        needed(test, true).into_iter().any(|(part, value)| {
            value
                && file
                    .definition(part)
                    .is_some_and(|asked| asked.node.index == variable.node.index)
        })
    })
}

/// The variables that are switched right next to an answer, with the name that answers: `sent = true; done(error);`.
fn flags<'s>(file: &File<'_, '_, 's>, root: Node<'s>) -> HashSet<(u32, String)> {
    let mut found = HashSet::new();
    for node in root.subtree().filter(|node| node.is("AssignmentExpression")) {
        let is_switch = node.node("right").is_some_and(|right| {
            matches!(plain_text(file.text, right).as_str(), "true" | "false") || is_nullish(right)
        });
        let block = node
            .parent()
            .and_then(|parent| parent.parent())
            .filter(|block| is_switch && block.is("BlockStatement"));
        let variable = node
            .node("left")
            .filter(|left| left.is("Identifier"))
            .and_then(|left| file.definition(left));
        let (Some(block), Some(variable)) = (block, variable.filter(|variable| variable.kind == DefKind::Variable))
        else {
            continue;
        };
        if node.node("right").is_some_and(is_nullish) && !is_asked_by(file, block, &variable) {
            continue;
        }
        for statement in block.nodes("body") {
            let given = match statement.kind() {
                "ExpressionStatement" => statement.node("expression"),
                "ReturnStatement" => statement.node("argument"),
                _ => None,
            };
            found.extend(
                given
                    .and_then(|given| answer_of(file, given))
                    .map(|answer| (variable.node.index, answer.name)),
            );
        }
    }
    found
}

/// Whether the identifier is a flag that remembers that the answer was given.
pub fn is_answered_flag<'s>(file: &File<'_, '_, 's>, node: Node<'s>, answer: &Answer) -> bool {
    let variable = Some(node)
        .filter(|node| node.is("Identifier"))
        .and_then(|node| file.definition(node));
    variable
        .filter(|variable| variable.kind == DefKind::Variable)
        .is_some_and(|variable| {
            let root = node.ancestors().last().unwrap_or(node);
            let flags = file.memory.flags.get_or_init(|| flags(file, root));
            flags.contains(&(variable.node.index, answer.name.clone()))
        })
}

/// The parts of a condition that all have to hold, each with the value it needs: `!ready && first`.
pub fn needed<'s>(test: Node<'s>, value: bool) -> Vec<(Node<'s>, bool)> {
    let test = bare(test);
    match test.text("operator").as_deref() {
        Some("!") if test.is("UnaryExpression") => test
            .node("argument")
            .map(|inner| needed(inner, !value))
            .unwrap_or_default(),
        Some("&&") if value && test.is("LogicalExpression") => {
            let sides = [test.node("left"), test.node("right")];
            sides
                .into_iter()
                .flatten()
                .flat_map(|side| needed(side, value))
                .collect()
        }
        _ => vec![(test, value)],
    }
}

fn runs_at_once(function: Node) -> bool {
    let callee = function
        .parent()
        .filter(|parent| parent.is("CallExpression"))
        .and_then(|call| call.node("callee"));
    callee
        .and_then(named_member)
        .is_some_and(|name| AT_ONCE.contains(&name.as_str()))
}

/// Whether a function that runs at another time gives the flag the other value.
fn is_switched_elsewhere<'s>(file: &File<'_, '_, 's>, flag: Node<'s>, value: bool) -> bool {
    let shown = plain_text(file.text, flag);
    let other = if value { "false" } else { "true" };
    let definition = |node: Node<'s>| file.definition(node).map(|definition| definition.name.index);
    let reader = file.function_around(flag);
    let root = flag.ancestors().last().unwrap_or(flag);
    root.subtree()
        .filter(|node| node.is("AssignmentExpression"))
        .any(|write| {
            let writer = file.function_around(write);
            let is_other = write
                .node("right")
                .is_some_and(|right| plain_text(file.text, right) == other);
            is_other
                && writer != reader
                && writer.is_some_and(|writer| !runs_at_once(writer))
                && write.node("left").is_some_and(|left| {
                    plain_text(file.text, left) == shown
                        && (!flag.is("Identifier") || definition(left) == definition(flag))
                })
        })
}

/// Whether a flag of an outer function still has the value it was made with.
fn is_unswitched<'s>(file: &File<'_, '_, 's>, flag: Node<'s>, value: bool) -> bool {
    let Some(variable) = file
        .definition(flag)
        .filter(|definition| definition.kind == DefKind::Variable)
    else {
        return false;
    };
    let init = variable.node.node("init").map(|init| plain_text(file.text, init));
    init.as_deref() == Some(if value { "true" } else { "false" }) && file.function_around(variable.name).is_some()
}

/// Whether the function asks for the flag again after the statement, so that what follows knows both values.
fn is_read_after<'s>(file: &File<'_, '_, 's>, statement: Node<'s>, flag: Node<'s>) -> bool {
    let shown = plain_text(file.text, flag);
    let function = file.function_around(statement).unwrap_or(statement);
    function
        .subtree()
        .any(|node| node.start() >= statement.end() && node.is(flag.kind()) && plain_text(file.text, node) == shown)
}

/// Whether the branch only answers while a flag says that it is not too late: a listener switches the flag, and what
/// follows is there for both. A function that refuses its own request has nothing left to do for it, unless it asks
/// for the flag again.
pub fn is_too_late_check<'s>(file: &File<'_, '_, 's>, branch: Branch<'s>, answer: &Answer) -> bool {
    let test = branch.node.node("test").filter(|_| branch.kind == Kind::If);
    let is_own = file.function_around(branch.node).is_some_and(|function| {
        function
            .nodes("params")
            .into_iter()
            .any(|param| is_identifier(Some(param), &answer.name))
    });
    let refuses_its_own = is_own && answer.weight == Weight::Refusal;
    let is_flag = |(flag, value): (Node<'s>, bool)| {
        let known = match flag.kind() {
            "Identifier" => is_unswitched(file, flag, value),
            "MemberExpression" => !is_own && flag.node("object").is_some_and(|object| object.is("ThisExpression")),
            _ => false,
        };
        let knows_both = || !refuses_its_own || is_read_after(file, branch.node, flag);
        known && knows_both() && is_switched_elsewhere(file, flag, value)
    };
    test.filter(|_| branch.node.node("consequent") == Some(branch.arm))
        .is_some_and(|test| needed(test, true).into_iter().any(is_flag))
}

/// Whether the branch only decides if a failure is passed on, and all that follows still deals with that failure:
/// `if (error) { if (options.report) done(error); connection.end(); return; }`. What is worked out from the failure is
/// no option.
pub fn stays_in_failure<'s>(file: &File<'_, '_, 's>, branch: Branch<'s>, answer: &Answer, works: &[u32]) -> bool {
    let Some(error) = answer.error.as_deref().filter(|_| branch.kind == Kind::If) else {
        return false;
    };
    let mentions = |node: Option<Node<'s>>| {
        node.is_some_and(|node| {
            std::iter::once(node)
                .chain(node.subtree())
                .any(|inner| is_identifier(Some(inner), error))
        })
    };
    let test = branch.node.node("test").map(bare);
    let is_option = test.is_some_and(|test| test.is("Identifier") || test.is("MemberExpression"));
    let shown = test.map(|test| plain_text(file.text, test)).unwrap_or_default();
    let is_worked_out = file.function_around(branch.node).is_some_and(|function| {
        function.subtree().any(|write| {
            let (target, value) = match write.kind() {
                "VariableDeclarator" => (write.node("id"), write.node("init")),
                "AssignmentExpression" => (write.node("left"), write.node("right")),
                _ => return false,
            };
            target.is_some_and(|target| plain_text(file.text, target) == shown) && mentions(value)
        })
    });
    if !is_option || is_worked_out || mentions(test) {
        return false;
    }
    let mut link = branch.node;
    while let Some(parent) = link.parent().filter(|_| !is_function(link)) {
        let is_failure = match parent.kind() {
            "IfStatement" => parent.node("consequent") == Some(link) && mentions(parent.node("test")),
            "CatchClause" => mentions(parent.node("param")),
            _ => false,
        };
        if is_failure {
            let inside: HashSet<u32> = link.subtree().map(|node| node.index).collect();
            return works.iter().all(|work| inside.contains(work));
        }
        link = parent;
    }
    false
}

/// Whether the expression switches the member that the branch asks for, so that the callback is called once:
/// `if (!self.settled) reject(error); self.settled = true;`.
pub fn is_settling<'s>(file: &File<'_, '_, 's>, branch: Branch<'s>, answer: &Answer, expression: Node<'s>) -> bool {
    let target = expression.node("left").filter(|left| {
        expression.is("AssignmentExpression") && left.is("MemberExpression") && answer.channel != Channel::Response
    });
    let test = branch.node.node("test").filter(|_| branch.kind == Kind::If);
    let value = expression
        .node("right")
        .map(|right| plain_text(file.text, right))
        .unwrap_or_default();
    target.zip(test).is_some_and(|(target, test)| {
        let shown = plain_text(file.text, target);
        needed(test, true)
            .into_iter()
            .any(|(part, holds)| plain_text(file.text, part) == shown && value == if holds { "false" } else { "true" })
    })
}

/// Whether the expression moves on the count that the branch asks for: `if (done === total) callback(); done++;`.
pub fn is_position<'s>(file: &File<'_, '_, 's>, branch: Branch<'s>, expression: Node<'s>) -> bool {
    let counted = expression
        .node("argument")
        .filter(|_| expression.is("UpdateExpression"));
    let test = branch.node.node("test").filter(|_| branch.kind == Kind::If);
    counted.zip(test).is_some_and(|(counted, test)| {
        Conditions { file }
            .reads(test)
            .contains(&plain_text(file.text, counted))
    })
}
