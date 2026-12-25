//! `flow/assignments.mts` and `flow/assertions.mts`: what a declaration or plain assignment tells about the
//! variable it sets, and what an assertion call guarantees after it.
use crate::typescript::rules::decided::built::{Built, to_built};
use crate::typescript::rules::decided::facts::{Fact, Known, fact_of_term};
use crate::typescript::rules::decided::scan::Scan;
use crate::typescript::rules::support::scope::DefKind;
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::rules::typed::types::is_declaration_file;
use crate::typescript::types::nodes::parse_handle;
use crate::typescript::types::server::Signature;
use crate::typescript::types::tables::{kind, type_flags};
use serde::Deserialize;
use serde_json::json;
use std::collections::HashSet;
use std::rc::Rc;

const ASSERT_MODULES: [&str; 4] = ["assert", "node:assert", "assert/strict", "node:assert/strict"];
const ASSERTS_IDENTIFIER: u32 = 3;

#[derive(Deserialize, Default)]
struct Predicate {
    kind: u32,
    #[serde(default, rename = "parameterIndex")]
    parameter_index: Option<i64>,
    #[serde(default, rename = "type")]
    asserted_type: Option<serde_json::Value>,
}

fn is_regex(node: Node) -> bool {
    node.get("regex") != Value::Null
}

/// `isConstant`: a literal, a negative number or a template without expressions.
fn is_constant(node: Node) -> bool {
    match node.kind() {
        "UnaryExpression" => {
            node.text("operator").as_deref() == Some("-")
                && node
                    .node("argument")
                    .is_some_and(|argument| argument.is("Literal") && matches!(argument.get("value"), Value::Number(_)))
        }
        "TemplateLiteral" => node.nodes("expressions").is_empty(),
        "Literal" => !is_regex(node),
        _ => false,
    }
}

fn assignments_of(node: Node) -> Vec<(Node, Node)> {
    if node.is("VariableDeclaration") {
        return node
            .nodes("declarations")
            .into_iter()
            .filter_map(|declarator| {
                Some((
                    declarator.node("id").filter(|id| id.is("Identifier"))?,
                    declarator.node("init")?,
                ))
            })
            .collect();
    }
    let expression = node.node("expression").filter(|_| node.is("ExpressionStatement"));
    let assignment = expression.filter(|expression| {
        expression.is("AssignmentExpression") && expression.text("operator").as_deref() == Some("=")
    });
    assignment
        .and_then(|assignment| {
            Some((
                assignment.node("left").filter(|left| left.is("Identifier"))?,
                assignment.node("right")?,
            ))
        })
        .into_iter()
        .collect()
}

impl<'s> Scan<'s, '_> {
    fn is_exact_copy(&self, node: Node) -> bool {
        node.is("Identifier") && self.is_typed(node, type_flags::STRING_LIKE | type_flags::BOOLEAN_LIKE)
    }

    /// `assignedFacts`: the variable equals a literal, or a variable of a string or boolean type.
    pub fn assigned_facts(&self, node: Node<'s>) -> Vec<Fact> {
        let mut facts = Vec::new();
        for (target, value) in assignments_of(node) {
            let is_self = value.is("Identifier") && value.name() == target.name();
            if is_self || !(is_constant(value) || self.is_exact_copy(value)) {
                continue;
            }
            let (target_name, text) = (target.name().unwrap_or_default().into_owned(), self.text(value));
            let built = Built::new(
                "binary",
                Some("==="),
                vec![to_built(target, self.file.text), to_built(value, self.file.text)],
            );
            let mut names = HashSet::from([target_name.clone()]);
            names.extend(
                value
                    .name()
                    .filter(|_| value.is("Identifier"))
                    .map(|name| name.into_owned()),
            );
            let reason = format!("`{target_name}` is set to `{text}` on line {}", self.line(node));
            facts.push(Rc::new(Known {
                term: built.term(),
                built,
                names,
                reads_members: false,
                reason: Some(reason),
            }));
        }
        facts
    }

    fn imported_from(&self, identifier: Node) -> Option<String> {
        let symbol = self.scopes.variable_by_name(&identifier.name()?, identifier.start())?;
        let definition = self.scopes.defs(symbol).into_iter().next()?;
        let declaration = definition.node.parent().filter(|parent| parent.is("ImportDeclaration"));
        (definition.kind == DefKind::ImportBinding).then_some(())?;
        declaration?
            .node("source")?
            .text("value")
            .map(|value| value.into_owned())
    }

    fn is_library_assert(&self, callee: Node) -> bool {
        let owner = if callee.is("MemberExpression") {
            callee.node("object")
        } else {
            Some(callee)
        };
        let owner = owner.filter(|owner| owner.is("Identifier"));
        owner
            .and_then(|owner| self.imported_from(owner))
            .is_some_and(|source| ASSERT_MODULES.contains(&source.as_str()))
    }

    fn library_fact(&self, call: Node<'s>, line: &str) -> Option<Fact> {
        let callee = call.node("callee")?;
        let arguments = call.list("arguments");
        let left = (*arguments.first()?)?;
        if !self.is_library_assert(callee) {
            return None;
        }
        let property = callee
            .node("property")
            .filter(|property| callee.is("MemberExpression") && property.is("Identifier"));
        let method = property.and_then(|property| property.name());
        if method.is_none() || method.as_deref() == Some("ok") {
            let reason = format!("line {line} throws unless `{}`", self.text(left));
            return Some(self.fact(left, true, Some(reason)));
        }
        let right = arguments.get(1).copied().flatten();
        let literal = |node: Node| node.is("Literal") && !is_regex(node);
        let tested = right.is_some_and(|right| literal(left) || literal(right));
        let right = right.filter(|_| method.as_deref() == Some("strictEqual") && tested)?;
        let equality = Built::new(
            "binary",
            Some("==="),
            vec![to_built(left, self.file.text), to_built(right, self.file.text)],
        );
        let text = format!("{} === {}", self.text(left), self.text(right));
        Some(fact_of_term(
            equality,
            true,
            Some(format!("line {line} throws unless `{text}`")),
        ))
    }

    fn project_fact(&self, call: Node<'s>, line: &str) -> Option<Fact> {
        let index = {
            let mut types = self.types?.borrow_mut();
            let handle = types.handle_at(Some(kind::CALL_EXPRESSION), call.start(), call.end())?;
            let signature: Result<Option<Signature>, String> =
                types.session.ask("getResolvedSignature", json!({ "location": handle }));
            let signature = types.answered(signature)?;
            let found: Result<Option<Predicate>, String> = types
                .session
                .ask("getTypePredicateOfSignature", json!({ "signature": signature.id }));
            let predicate = types.answered(found)?;
            let file = signature
                .declaration
                .as_deref()
                .and_then(parse_handle)
                .map(|(_, _, path)| path.to_string());
            let is_project = file.is_some_and(|file| !is_declaration_file(&file) && !file.contains("node_modules"));
            let asserts = predicate.kind == ASSERTS_IDENTIFIER
                && predicate.asserted_type.as_ref().is_none_or(serde_json::Value::is_null);
            if !(asserts && is_project) {
                return None;
            }
            usize::try_from(predicate.parameter_index?).ok()?
        };
        let argument = (*call.list("arguments").get(index)?)?;
        Some(self.fact(
            argument,
            true,
            Some(format!("line {line} throws unless `{}`", self.text(argument))),
        ))
    }

    /// `assertionFacts`: after a call statement to `node:assert` or a project function with an `asserts` signature.
    pub fn assertion_facts(&self, node: Node<'s>) -> Vec<Fact> {
        let call = node
            .node("expression")
            .filter(|call| node.is("ExpressionStatement") && call.is("CallExpression") && !call.flag("optional"));
        let Some(call) = call else { return Vec::new() };
        let line = self.line(node);
        self.library_fact(call, &line)
            .or_else(|| self.project_fact(call, &line))
            .into_iter()
            .collect()
    }
}
