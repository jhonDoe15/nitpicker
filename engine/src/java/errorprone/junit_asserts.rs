//! TheoryButNoTheories, JUnitParameterMethodNotFound, TryFailThrowable and UseCorrectAssertInTests.
use super::Context;
use super::consts::{Const, constant};
use super::fix_helpers::qualify_type;
use super::fixes::Fix;
use super::guice::annotations;
use super::hierarchy::closure;
use super::junit_init::{annotated_on_overridden, enclosing_class, runner_annotation};
use super::nodes::unparenthesized;
use super::positions::arguments;
use super::testcode::is_junit_test_code;
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::nodes::sitter::code_children;
use crate::engine::source::{children, named_children, parent, walk};
use crate::java::errorprone::type_use::argument_pairs;
use crate::java::helpers::class_members;
use crate::java::types::model::Type;
use tree_sitter::Node;

const THEORIES: &str = "org.junit.experimental.theories.Theories";
const THEORY_TYPES: [&str; 3] = [
    "org.junit.experimental.theories.Theory",
    "org.junit.experimental.theories.DataPoint",
    "org.junit.experimental.theories.DataPoints",
];
const TEST_RUNNERS: [&str; 2] = [
    "org.mockito.junit.MockitoJUnitRunner",
    "org.junit.runners.BlockJUnit4ClassRunner",
];

pub fn theory_but_no_theories(context: &Context, class: Node) {
    if !matches!(
        class.tag(),
        "class_declaration"
            | "interface_declaration"
            | "enum_declaration"
            | "record_declaration"
            | "annotation_type_declaration"
    ) {
        return;
    }
    if runner_annotation(context, class, None, &TEST_RUNNERS).is_none()
        || runner_annotation(context, class, None, &[THEORIES]).is_some()
    {
        return;
    }
    let annotated = class_members(class).into_iter().any(|member| {
        annotations(context, member)
            .iter()
            .any(|(_, name)| THEORY_TYPES.contains(&name.as_str()))
    });
    if !annotated {
        return;
    }
    let Some(run_with) = annotations(context, class)
        .into_iter()
        .map(|(annotation, _)| annotation)
        .find(|annotation| {
            annotation
                .child_by_field_name("name")
                .is_some_and(|name| context.text(name).rsplit('.').next() == Some("RunWith"))
        })
    else {
        return;
    };
    let mut fix = Fix::new();
    let theories = qualify_type(context, class, THEORIES, &mut fix);
    let fix = fix.and(
        run_with.start_byte(),
        run_with.end_byte(),
        format!("@RunWith({theories}.class)"),
    );
    let message = "This test has members annotated with @Theory, @DataPoint, or @DataPoints but is using the default JUnit4 runner.";
    context.report_fixed(
        "TheoryButNoTheories",
        class,
        super::nodes::class_position(class),
        message,
        &[fix],
    );
}

fn method_names(context: &Context, class: &str) -> Vec<String> {
    let index = context.resolver.index;
    let mut names = Vec::new();
    for owner in std::iter::once(class.to_string()).chain(closure(index, class)) {
        if let Some(info) = index.get(&owner) {
            names.extend(info.methods.iter().map(|method| method.name.clone()));
        }
    }
    names
}

fn pascal_case(name: &str) -> String {
    let mut chars = name.chars();
    match chars.next() {
        Some(first) => first.to_ascii_uppercase().to_string() + chars.as_str(),
        None => String::new(),
    }
}

pub fn junit_parameter_method_not_found(context: &Context, method: Node) {
    if method.tag() != "method_declaration" || method.child_by_field_name("body").is_none() {
        return;
    }
    let mut annotations = annotations(context, method).into_iter();
    let Some((parameters, _)) = annotations.find(|(_, name)| name == "junitparams.Parameters") else {
        return;
    };
    let Some(class) = enclosing_class(method) else { return };
    if runner_annotation(context, class, None, &["junitparams.JUnitParamsRunner"]).is_none() {
        return;
    }
    if !annotated_on_overridden(context, method, &["org.junit.Test"])
        || annotated_on_overridden(context, method, &["org.junit.Ignore"])
    {
        return;
    }
    let Some((required, mut in_source)) = provider_names(context, method, parameters) else {
        return;
    };
    if in_source.is_empty() {
        let Some(own) = context.resolver.scope.names.get(&class.id()) else {
            return;
        };
        in_source = method_names(context, own);
    }
    let missing: Vec<&String> = required.iter().filter(|name| !in_source.contains(name)).collect();
    if missing.is_empty() {
        return;
    }
    let listed = missing.iter().map(|name| name.as_str()).collect::<Vec<_>>().join(",");
    let at = method
        .child_by_field_name("name")
        .map_or(method.start_byte(), |name| name.start_byte());
    context.report_fixed(
        "JUnitParameterMethodNotFound",
        method,
        at,
        &format!("{listed} method(s) not found"),
        &[],
    );
}

/// The sorted names of the methods that give the parameters, and the methods of the class the annotation names.
fn provider_names(context: &Context, method: Node, annotation: Node) -> Option<(Vec<String>, Vec<String>)> {
    let pairs = argument_pairs(context, annotation);
    if pairs.is_empty() {
        let name = context.text(method.child_by_field_name("name")?);
        return Some((vec![format!("parametersFor{}", pascal_case(name))], Vec::new()));
    }
    let value = |wanted: &str| pairs.iter().find(|(key, _)| key == wanted).map(|(_, value)| *value);
    let Some(listed) = value("method") else {
        return Some((Vec::new(), Vec::new()));
    };
    let Some(Const::Str(listed)) = constant(context, listed) else {
        return None;
    };
    let required = listed
        .split(',')
        .map(|part| part.trim_matches(char::is_whitespace).to_string());
    let mut required: Vec<String> = required.collect();
    required.sort_by_key(|name| name.encode_utf16().collect::<Vec<u16>>());
    required.dedup();
    let source = value("source").and_then(|source| context.resolver.type_of(source));
    let in_source = match source {
        Some(Type::Class(_, given)) => match given.first() {
            Some(Type::Class(owner, _)) => method_names(context, owner),
            _ => Vec::new(),
        },
        _ => Vec::new(),
    };
    Some((required, in_source))
}

const ASSERT_CLASSES: [&str; 3] = ["org.junit.Assert", "junit.framework.Assert", "junit.framework.TestCase"];

fn fail_or_assert(context: &Context, statement: Node) -> bool {
    let Some(call) = statement
        .named_child(0)
        .filter(|call| statement.kind() == "expression_statement" && call.kind() == "method_invocation")
    else {
        return false;
    };
    let Some(name) = call.child_by_field_name("name").map(|name| context.text(name)) else {
        return false;
    };
    if !(name.starts_with("assert") || name.starts_with("fail")) {
        return false;
    }
    let Some(resolved) = context.resolver.resolve_call(call) else {
        return false;
    };
    resolved.method.is_static
        && (ASSERT_CLASSES.contains(&resolved.declaring.as_str()) || resolved.declaring.ends_with("MoreAsserts"))
}

#[derive(PartialEq)]
enum Caught {
    Error,
    Throwable,
    Assertion,
}

fn caught_type(context: &Context, parameter: Node) -> Option<Caught> {
    let kind = children(parameter)
        .into_iter()
        .find(|part| part.kind() == "catch_type")?;
    let listed = named_children(kind);
    let [only] = listed.as_slice() else { return None };
    match context.resolver.type_node(*only)? {
        Type::Class(name, _) => match name.as_str() {
            "java.lang.Throwable" => Some(Caught::Throwable),
            "java.lang.Error" => Some(Caught::Error),
            "java.lang.AssertionError" | "junit.framework.AssertionFailedError" => Some(Caught::Assertion),
            _ => None,
        },
        _ => None,
    }
}

fn message_snippet(context: &Context, fail: Node, others: bool) -> String {
    let Some(call) = fail.named_child(0) else {
        return String::new();
    };
    let first_is_string = context.resolver.resolve_call(call).is_some_and(|resolved| {
        resolved
            .method
            .parameters
            .first()
            .is_some_and(|first| *first == Type::class("java.lang.String"))
    });
    match arguments(call).first() {
        Some(first) if first_is_string => format!("{}{}", context.text(*first), if others { ", " } else { "" }),
        _ => String::new(),
    }
}

pub fn try_fail_throwable(context: &Context, tree: Node) {
    if !matches!(tree.tag(), "try_statement" | "try_with_resources_statement") {
        return;
    }
    let Some(block) = tree.child_by_field_name("body") else {
        return;
    };
    let Some(fail) = code_children(block)
        .into_iter()
        .find(|statement| fail_or_assert(context, *statement))
    else {
        return;
    };
    let catches: Vec<Node> = children(tree)
        .into_iter()
        .filter(|part| part.kind() == "catch_clause")
        .collect();
    let [catch] = catches.as_slice() else { return };
    let mut parts = children(*catch).into_iter();
    let Some(parameter) = parts.find(|part| part.kind() == "catch_formal_parameter") else {
        return;
    };
    let (Some(kind), Some(handler)) = (caught_type(context, parameter), catch.child_by_field_name("body")) else {
        return;
    };
    if !code_children(handler).is_empty() {
        return;
    }
    let name = parameter
        .child_by_field_name("name")
        .map_or_default(|name| context.text(name));
    let mut fixes = Vec::new();
    if kind == Caught::Throwable {
        fixes.push(Fix::replace(
            parameter.start_byte(),
            parameter.end_byte(),
            format!("Exception {name}"),
        ));
    }
    if kind == Caught::Assertion {
        let message = message_snippet(context, fail, false);
        fixes.push(Fix::replace(
            fail.start_byte(),
            fail.end_byte(),
            format!("throw new Error({message});"),
        ));
    }
    fixes.push(late_failure_fix(context, tree, (fail, handler)));
    let text = "Catching Throwable/Error masks failures from fail() or assert*() in the try block";
    context.report_fixed(
        "TryFailThrowable",
        tree,
        parameter
            .child_by_field_name("name")
            .map_or(parameter.start_byte(), |name| name.start_byte()),
        text,
        &fixes,
    );
}

/// Moves the failure behind the `try`, where the handler can't catch it.
fn late_failure_fix(context: &Context, tree: Node, (fail, handler): (Node, Node)) -> Fix {
    let owner = parent(tree).and_then(parent).map_or("", |owner| owner.kind());
    let is_last_of_method = matches!(
        owner,
        "method_declaration" | "constructor_declaration" | "compact_constructor_declaration"
    ) && parent(tree).is_some_and(|block| {
        matches!(block.kind(), "block" | "constructor_body") && code_children(block).last() == Some(&tree)
    });
    let message = message_snippet(context, fail, !is_last_of_method);
    let fix = Fix::new().delete(fail.start_byte(), fail.end_byte());
    if is_last_of_method {
        return fix
            .and(handler.start_byte(), handler.end_byte(), "{ return; }")
            .insert(tree.end_byte(), format!("fail({message});"));
    }
    fix.insert(tree.start_byte(), "boolean threw = false;")
        .and(handler.start_byte(), handler.end_byte(), "{ threw = true; }")
        .insert(tree.end_byte(), format!("assertTrue({message}threw);"))
}

fn skip_parens(node: Node) -> Node {
    unparenthesized(node)
}

fn add_fix(context: &Context, fix: Fix, expression: Node, assertion: Node, method: &str) -> Fix {
    let detail = named_children(assertion).get(1).copied();
    let source = context.text(skip_parens(expression));
    let replacement = match detail {
        None => format!("assertThat({source}).{method}"),
        Some(detail) => {
            let string = context
                .resolver
                .type_of(detail)
                .is_some_and(|kind| kind == Type::class("java.lang.String"));
            format!(
                "assertWithMessage({}{}).that({source}).{method}",
                context.text(detail),
                if string { "" } else { ".toString()" }
            )
        }
    };
    fix.with_imports()
        .and(assertion.start_byte(), assertion.end_byte(), replacement)
}

fn equality_fix(context: &Context, fix: Fix, assertion: Node, equal: bool) -> Fix {
    let condition = skip_parens(named_children(assertion)[0]);
    let (Some(left), Some(right)) = (
        condition.child_by_field_name("left"),
        condition.child_by_field_name("right"),
    ) else {
        return fix;
    };
    let null = |side: Node| side.kind() == "null_literal";
    let (is_null, not_null) = ("isNull();", "isNotNull();");
    let primitive = |side: Node| matches!(context.resolver.type_of(side), Some(Type::Primitive(_)));
    if null(left) {
        add_fix(context, fix, right, assertion, if equal { is_null } else { not_null })
    } else if null(right) {
        add_fix(context, fix, left, assertion, if equal { is_null } else { not_null })
    } else if primitive(left) || primitive(right) {
        let call = if equal { "isEqualTo" } else { "isNotEqualTo" };
        add_fix(
            context,
            fix,
            left,
            assertion,
            &format!("{call}({});", context.text(right)),
        )
    } else {
        let call = if equal {
            "isSameInstanceAs"
        } else {
            "isNotSameInstanceAs"
        };
        add_fix(
            context,
            fix,
            left,
            assertion,
            &format!("{call}({});", context.text(right)),
        )
    }
}

fn replace_assert(context: &Context, fix: Fix, assertion: Node) -> Fix {
    let condition = skip_parens(named_children(assertion)[0]);
    if condition.kind() == "unary_expression"
        && condition
            .child_by_field_name("operator")
            .is_some_and(|operator| context.text(operator) == "!")
    {
        let Some(operand) = condition.child_by_field_name("operand") else {
            return fix;
        };
        return add_fix(context, fix, operand, assertion, "isFalse();");
    }
    if condition.kind() == "method_invocation"
        && condition
            .child_by_field_name("name")
            .is_some_and(|name| context.text(name) == "equals")
    {
        let instance = context
            .resolver
            .resolve_call(condition)
            .is_some_and(|resolved| !resolved.method.is_static);
        if let (true, Some(receiver), Some(first)) = (
            instance,
            condition.child_by_field_name("object"),
            arguments(condition).first().copied(),
        ) {
            return add_fix(
                context,
                fix,
                receiver,
                assertion,
                &format!("isEqualTo({});", context.text(skip_parens(first))),
            );
        }
    }
    if condition.kind() == "binary_expression" {
        match condition
            .child_by_field_name("operator")
            .map(|operator| context.text(operator))
        {
            Some("==") => return equality_fix(context, fix, assertion, true),
            Some("!=") => return equality_fix(context, fix, assertion, false),
            _ => {}
        }
    }
    add_fix(context, fix, condition, assertion, "isTrue();")
}

pub fn use_correct_assert_in_tests(context: &Context, method: Node) {
    if !matches!(
        method.tag(),
        "method_declaration" | "constructor_declaration" | "compact_constructor_declaration"
    ) || method.child_by_field_name("body").is_none()
        || !(is_junit_test_code(context, method) || context.test_only())
    {
        return;
    }
    let mut asserts = Vec::new();
    walk(method, |node| {
        if node.kind() == "assert_statement" {
            asserts.push(node);
        }
    });
    let Some(first) = asserts.first().copied() else { return };
    let mut fix = Fix::new();
    for assertion in &asserts {
        fix = replace_assert(context, fix, *assertion);
    }
    let message = "Java assert is used in testing code. For testing purposes, prefer using Truth-based assertions.";
    context.report_fixed("UseCorrectAssertInTests", method, first.start_byte(), message, &[fix]);
}
