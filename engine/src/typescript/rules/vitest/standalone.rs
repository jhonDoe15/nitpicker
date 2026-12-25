//! no-standalone-expect of eslint-plugin-jest 29.17.0 (MIT): an `expect` outside a test, or directly in a suite. The
//! rule keeps a stack of the blocks it is in, pushed and popped on ESLint's enter and exit order as the plugin does,
//! including its quirks: a test called through a member (`it.only`) or a tagged `each` table is pushed and not popped.
//! The preset gives the rule no options, so `additionalTestBlockFunctions` is not read.
use super::calls::{Calls, Kind, Parsed};
use super::jest_calls::is_function_expression;
use super::{Found, Place};
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::testing_library::nodes::accessor;

pub const RULE: &str = "jest/no-standalone-expect";

#[derive(Clone, Copy, PartialEq)]
enum Block {
    Test,
    Function,
    Describe,
    Hook,
    Arrow,
    Template,
}

#[derive(Default)]
pub struct Standalone {
    stack: Vec<Block>,
}

fn is_before_each<'v>(node: Node<'v>, calls: &mut Calls<'_, '_, 'v>) -> bool {
    match calls.call(node).as_deref() {
        Some(Parsed::Call(call)) => call.kind == Kind::Hook && call.name == "beforeEach",
        _ => false,
    }
}

fn is_tagged(node: Node) -> bool {
    node.node("callee")
        .is_some_and(|callee| callee.is("TaggedTemplateExpression"))
}

/// `getBlockType`: the body of a declared function or of a function a variable holds, or of a suite's callback.
fn block_type<'v>(statement: Node<'v>, calls: &mut Calls<'_, '_, 'v>) -> Option<Block> {
    let function = statement.parent()?;
    if function.is("FunctionDeclaration") {
        return Some(Block::Function);
    }
    if !is_function_expression(function) {
        return None;
    }
    let holder = function.parent()?;
    if holder.is("VariableDeclarator") {
        return Some(Block::Function);
    }
    (holder.is("CallExpression") && calls.is(holder, &[Kind::Describe])).then_some(Block::Describe)
}

impl Standalone {
    pub fn call<'v>(&mut self, node: Node<'v>, calls: &mut Calls<'_, '_, 'v>, found: &mut Found) {
        let parsed = calls.call(node);
        if let Some(Parsed::Call(call)) = parsed.as_deref()
            && call.kind == Kind::Expect
        {
            let on_member = call.head.parent().is_some_and(|parent| parent.is("MemberExpression"));
            let counting = matches!(
                accessor(call.members.first().copied()).as_deref(),
                Some("assertions" | "hasAssertions")
            );
            if on_member && call.members.len() == 1 && (self.stack.last() == Some(&Block::Hook) || !counting) {
                return;
            }
            let parent = self.stack.iter().rev().find(|block| **block != Block::Hook);
            if parent.is_none_or(|block| *block == Block::Describe) {
                found.push((
                    RULE,
                    Place::Range(node.start(), node.end()),
                    "Expect must be inside of a test block".to_string(),
                ));
            }
            return;
        }
        if matches!(parsed.as_deref(), Some(Parsed::Call(call)) if call.kind == Kind::Test) {
            self.stack.push(Block::Test);
        } else if is_before_each(node, calls) {
            self.stack.push(Block::Hook);
        }
        if is_tagged(node) {
            self.stack.push(Block::Template);
        }
    }

    pub fn exit_call<'v>(&mut self, node: Node<'v>, calls: &mut Calls<'_, '_, 'v>) {
        let Some(top) = self.stack.last().copied() else { return };
        let through_member = node.node("callee").is_some_and(|callee| callee.is("MemberExpression"));
        let closes = match top {
            Block::Test => calls.is(node, &[Kind::Test]) && !through_member,
            Block::Hook => is_before_each(node, calls),
            Block::Template => is_tagged(node),
            _ => false,
        };
        if closes {
            self.stack.pop();
        }
    }

    pub fn block<'v>(&mut self, statement: Node<'v>, calls: &mut Calls<'_, '_, 'v>) {
        if let Some(block) = block_type(statement, calls) {
            self.stack.push(block);
        }
    }

    pub fn exit_block<'v>(&mut self, statement: Node<'v>, calls: &mut Calls<'_, '_, 'v>) {
        if self
            .stack
            .last()
            .is_some_and(|top| Some(*top) == block_type(statement, calls))
        {
            self.stack.pop();
        }
    }

    pub fn arrow(&mut self, node: Node) {
        if !node.parent().is_some_and(|parent| parent.is("CallExpression")) {
            self.stack.push(Block::Arrow);
        }
    }

    pub fn exit_arrow(&mut self) {
        if self.stack.last() == Some(&Block::Arrow) {
            self.stack.pop();
        }
    }
}
