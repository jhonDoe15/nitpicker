//! `value-checks.mts`: the conditions and checking calls of a file, read once for all of its queries.
use super::paths::{declaration_of, plain_text, unwrapped};
use crate::typescript::rules::effects::views::At;
use crate::typescript::rules::program_index::nodes::{callee_name, descendants};
use crate::typescript::rules::queries::js_patterns::js_pattern;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::tables::{kind as k, type_flags};
use regex::Regex;
use std::sync::LazyLock;

static CHECK: LazyLock<Regex> = LazyLock::new(|| {
    js_pattern(
        "^(?:assert|check|ensure|expect|invariant|require|validate|verify)(?:$|[A-Z_])",
        false,
    )
});
const LEAVING_CALLS: [&str; 6] = [
    "exit",
    "forbidden",
    "notFound",
    "permanentRedirect",
    "redirect",
    "unauthorized",
];

/// How the code after a condition is left when the condition fails or holds.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Leaving {
    Statement,
    Call,
}

pub struct Test {
    pub holder: At,
    pub condition: At,
    /// The names and paths the condition reads.
    pub reads: Vec<String>,
    /// The names and paths an `if` hands to a call.
    pub passed: Vec<String>,
    leaving: Option<Option<Leaving>>,
    answers: Option<Vec<String>>,
}

#[derive(Default)]
pub struct Checks {
    pub calls: Vec<At>,
    pub tests: Vec<Test>,
}

/// The node's path when it is a whole one, not the start of a longer one.
fn path_text(node: &At) -> Option<String> {
    let named = node.is(k::IDENTIFIER) || node.is(k::PROPERTY_ACCESS_EXPRESSION);
    let inside = node
        .parent()
        .is_some_and(|parent| parent.is(k::PROPERTY_ACCESS_EXPRESSION));
    (named && !inside).then(|| plain_text(node))
}

fn reads_of(tree: &At) -> Vec<String> {
    descendants(tree).iter().filter_map(path_text).collect()
}

fn passed_in(tree: &At) -> Vec<String> {
    let calls = descendants(tree).into_iter().filter(|node| node.is(k::CALL_EXPRESSION));
    calls
        .flat_map(|call| call.listed("arguments"))
        .filter_map(|given| path_text(&given))
        .collect()
}

fn is_answer(value: &At) -> bool {
    let answer = unwrapped(value);
    match answer.kind() {
        k::PREFIX_UNARY_EXPRESSION | k::BINARY_EXPRESSION => true,
        k::CALL_EXPRESSION => callee_name(&answer).as_deref() == Some("Boolean"),
        _ => false,
    }
}

fn answers_in(types: &mut Types, condition: &At) -> Vec<String> {
    let mut found = Vec::new();
    for name in descendants(condition).iter().filter(|node| node.is(k::IDENTIFIER)) {
        let declaration = declaration_of(types, name).filter(|declaration| declaration.is(k::VARIABLE_DECLARATION));
        if let Some(value) = declaration
            .and_then(|declaration| declaration.child("initializer"))
            .filter(is_answer)
        {
            found.extend(reads_of(&value));
        }
    }
    found
}

fn leaves_by_call(types: &mut Types, statement: &At) -> bool {
    let Some(expression) = statement.child("expression") else {
        return false;
    };
    let call = if expression.is(k::AWAIT_EXPRESSION) {
        expression.child("expression")
    } else {
        Some(expression)
    };
    let Some(call) = call.filter(|call| call.is(k::CALL_EXPRESSION)) else {
        return false;
    };
    let known = callee_name(&call).is_some_and(|name| LEAVING_CALLS.contains(&name.as_str()));
    known
        || types
            .type_at_handle(&call.handle())
            .is_some_and(|kind| kind.flags & type_flags::NEVER != 0)
}

fn leaving_of(types: &mut Types, statement: Option<At>) -> Option<Leaving> {
    let statement = statement?;
    match statement.kind() {
        k::BLOCK => leaving_of(types, statement.listed("statements").pop()),
        k::EXPRESSION_STATEMENT => leaves_by_call(types, &statement).then_some(Leaving::Call),
        k::RETURN_STATEMENT | k::THROW_STATEMENT | k::BREAK_STATEMENT | k::CONTINUE_STATEMENT => {
            Some(Leaving::Statement)
        }
        _ => None,
    }
}

impl Test {
    fn of(node: &At) -> Option<Test> {
        let condition = match node.kind() {
            k::IF_STATEMENT => node.child("expression"),
            k::CONDITIONAL_EXPRESSION => node.child("condition"),
            k::BINARY_EXPRESSION
                if node
                    .child("operatorToken")
                    .is_some_and(|token| token.is(k::AMPERSAND_AMPERSAND_TOKEN)) =>
            {
                node.child("left")
            }
            _ => None,
        }?;
        let branches = node.is(k::IF_STATEMENT);
        let passed = if branches { passed_in(&condition) } else { Vec::new() };
        Some(Test {
            holder: node.clone(),
            reads: reads_of(&condition),
            passed,
            condition,
            leaving: if branches { None } else { Some(None) },
            answers: None,
        })
    }

    pub fn leaving(&mut self, types: &mut Types) -> Option<Leaving> {
        if let Some(known) = self.leaving {
            return known;
        }
        let found = leaving_of(types, self.holder.child("thenStatement"))
            .or_else(|| leaving_of(types, self.holder.child("elseStatement")));
        self.leaving = Some(found);
        found
    }

    /// The names and paths behind the yes-or-no variables the condition reads.
    pub fn answers(&mut self, types: &mut Types) -> &[String] {
        if self.answers.is_none() {
            self.answers = Some(answers_in(types, &self.condition));
        }
        self.answers.as_deref().unwrap_or_default()
    }
}

/// `checksIn`.
pub fn checks_in(root: &At) -> Checks {
    let nodes = descendants(root);
    let is_check =
        |node: &&At| node.is(k::CALL_EXPRESSION) && callee_name(node).is_some_and(|name| CHECK.is_match(&name));
    Checks {
        calls: nodes.iter().filter(is_check).cloned().collect(),
        tests: nodes.iter().filter_map(Test::of).collect(),
    }
}
