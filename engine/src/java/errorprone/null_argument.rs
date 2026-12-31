//! NullArgumentForNonNullParameter (Error Prone 2.50.0): an argument that is definitely null, passed to a parameter
//! Error Prone takes as non-null, in a call, a `new`, a `this(...)`/`super(...)` or an enum constant.
//!
//! An argument is definitely null (`NullnessUtils.hasDefinitelyNullBranch`) when it is `null`, or a parenthesised
//! expression, a cast or an assignment of one, or a `?:` with such a branch (or of the shape `x == null ? x : ...`), a
//! switch expression with such a rule, `Optional.orNull()`, `Optional.orElse(null)`, `Strings.emptyToNull(...)`, or any
//! expression of type `Void`. Error Prone passes it no set of known-null locals, so a local set to `null` does not count.
//!
//! The parameter is non-null (`argumentMustBeNonNull`) when it is primitive, the parameter of `Optional.of` or of
//! `ArgumentCaptor.forClass`, or, unless it carries a nullable annotation, when the nearest `@NullMarked` around it
//! (method, classes, package, in that order, stopped by a nearer `@NullUnmarked`) sits in `com.google.common`: the
//! check's default `Nullness:Conservative` trusts null-marked code there only, and a non-null annotation alone adds
//! nothing. Outside `com.google.common` no other parameter is non-null, whatever its annotations or type. Varargs
//! methods and constructors of inner classes (they take the enclosing instance first) are skipped, and so is a call
//! in a block that is expected to throw (`assertThrows`, a `try` that catches `NullPointerException`).
//!
//! The engine hands the file back for this check wherever it cannot tell: a syntax error or a unicode escape that
//! changes how javac reads the file (the whole file), a call it cannot resolve that is given `null`, or an argument of
//! unknown type where `void_may_matter`, a class it does not know. For a
//! parameter that may be non-null, it hands back an argument or catch type it cannot type, an anonymous class and a
//! union in a `catch`. Inside `com.google.common` it also hands back a parameter with both a nullable and a non-null
//! annotation, a nullable annotation on an array parameter whose class it does not know or a nullable mark written
//! inside the array's type (Error Prone reads only annotations on the array type itself), a type variable with a
//! bound, and an enclosing class it does not know.
use super::Context;
use super::nodes::unparenthesized;
use super::null_check_gate::{non_null, nullable};
use super::parts::{arguments, preferred};
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::source::{SourceFile, children, named_children, parent, walk};
use crate::java::helpers::simple_name;
use crate::java::types::expr::{Call, Receiver};
use crate::java::types::model::{ClassInfo, Method, Type, flag, target};
use crate::java::types::scope::type_parameter;
use tree_sitter::Node;

const CHECK: &str = "NullArgumentForNonNullParameter";
const NULL_MARKED: &str = "org.jspecify.annotations.NullMarked";
const NULL_UNMARKED: &str = "org.jspecify.annotations.NullUnmarked";
const OPTIONAL: &str = "java.util.Optional";
const GUAVA_OPTIONAL: &str = "com.google.common.base.Optional";
const STRINGS: &str = "com.google.common.base.Strings";
const ARGUMENT_CAPTOR: &str = "org.mockito.ArgumentCaptor";
const VOID: &str = "java.lang.Void";
const NULL_POINTER: &str = "java.lang.NullPointerException";
const CLASS: &str = "java.lang.Class";
const TRUSTED_PACKAGE: &str = "com.google.common";

/// Whether an expression of type `Void` counts towards a definitely null branch.
#[derive(Clone, Copy, PartialEq)]
enum Voids {
    Counted,
    Ignored,
}

/// What the engine knows about a question: yes, no, or that it does not model the answer.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Know {
    Yes,
    No,
    Unsure,
}

impl Know {
    /// Either one: yes beats unsure beats no.
    fn or(self, other: Know) -> Know {
        match (self, other) {
            (Know::Yes, _) | (_, Know::Yes) => Know::Yes,
            (Know::Unsure, _) | (_, Know::Unsure) => Know::Unsure,
            _ => Know::No,
        }
    }

    /// Both: no beats unsure beats yes.
    fn and(self, other: Know) -> Know {
        match (self, other) {
            (Know::No, _) | (_, Know::No) => Know::No,
            (Know::Unsure, _) | (_, Know::Unsure) => Know::Unsure,
            _ => Know::Yes,
        }
    }

    fn of(answer: bool) -> Know {
        if answer { Know::Yes } else { Know::No }
    }
}

pub fn null_argument(context: &Context, root: Node) {
    if root.has_error() || has_lexical_escape(context.file) {
        context.hand_back(CHECK, root);
        return;
    }
    walk(root, |node| {
        if matches!(
            node.tag(),
            "method_invocation" | "object_creation_expression" | "explicit_constructor_invocation" | "enum_constant"
        ) {
            call(context, node);
        }
    });
}

/// A unicode escape outside a string, character or comment can spell any token, and inside one it can still end the
/// literal or the comment (a quote, a backslash, a line end, `*` or `/`): such a file reads differently to javac.
pub(super) fn has_lexical_escape(file: &SourceFile) -> bool {
    let text = file.text.as_bytes();
    let mut at = 0;
    while at + 1 < text.len() {
        if text[at] != b'\\' {
            at += 1;
            continue;
        }
        let slashes = text[..=at].iter().rev().take_while(|byte| **byte == b'\\').count();
        let marks = text[at + 1..].iter().take_while(|byte| **byte == b'u').count();
        let digits = std::str::from_utf8(text.get(at + 1 + marks..at + 5 + marks).unwrap_or_default()).ok();
        let value = digits.and_then(|digits| u32::from_str_radix(digits, 16).ok());
        match value {
            Some(value) if slashes % 2 == 1 && marks > 0 => {
                if !in_literal_or_comment(file, at) || matches!(value, 0x22 | 0x27 | 0x2a | 0x2f | 0x5c | 0x0a | 0x0d) {
                    return true;
                }
                at += 1 + marks + 4;
            }
            _ => at += 1,
        }
    }
    false
}

fn in_literal_or_comment(file: &SourceFile, offset: usize) -> bool {
    let mut current = file.tree.root_node().descendant_for_byte_range(offset, offset);
    while let Some(node) = current {
        if matches!(
            node.kind(),
            "string_literal" | "character_literal" | "line_comment" | "block_comment" | "string_fragment"
        ) {
            return true;
        }
        current = parent(node);
    }
    false
}

fn call(context: &Context, node: Node) {
    let args = arguments(node);
    let branches = |voids| args.iter().map(move |argument| null_branch(context, *argument, voids));
    let nulls: Vec<Know> = branches(Voids::Counted).collect();
    if nulls.iter().all(|found| *found == Know::No) {
        return;
    }
    let resolved = match node.kind() {
        "method_invocation" => context.resolver.resolve_call(node),
        _ => context.resolver.call_formals(node).map(|(resolved, _)| resolved),
    };
    let Some(resolved) = resolved else {
        if branches(Voids::Ignored).any(|null| null != Know::No) || void_may_matter(context, node) {
            context.hand_back(CHECK, node);
        }
        return;
    };
    let method = &resolved.method;
    let outer = has_extra_parameter(context, &resolved);
    if method.varargs || outer == Know::Yes {
        return;
    }
    let Some(info) = context
        .resolver
        .index
        .get(&resolved.declaring)
        .filter(|_| outer == Know::No)
    else {
        context.hand_back(CHECK, node);
        return;
    };
    let anonymous = children(node).iter().any(|part| part.kind() == "class_body");
    for (at, (argument, null)) in args.iter().zip(&nulls).enumerate().take(method.parameters.len()) {
        let mut verdict = null.and(non_null_parameter(context, info, method, at));
        if verdict != Know::No {
            verdict = verdict.and(expected_to_throw(context, node).not());
        }
        if verdict == Know::Yes && anonymous {
            // The anonymous class's own constructor is what Error Prone reads: its parameters and scope are not
            // modelled.
            verdict = Know::Unsure;
        }
        match verdict {
            Know::Yes => context.report(CHECK, node, preferred(*argument), &message(info, method, at)),
            Know::Unsure => context.hand_back(CHECK, node),
            Know::No => {}
        }
    }
}

impl Know {
    fn not(self) -> Know {
        match self {
            Know::Yes => Know::No,
            Know::No => Know::Yes,
            Know::Unsure => Know::Unsure,
        }
    }
}

fn message(info: &ClassInfo, method: &Method, at: usize) -> String {
    let name = method
        .names
        .get(at)
        .filter(|name| !name.is_empty())
        .cloned()
        .unwrap_or_else(|| format!("arg{at}"));
    let constructor = method.name == "<init>";
    let owner = if constructor {
        simple_name(&info.name).to_string()
    } else {
        method.name.clone()
    };
    format!(
        "Null is not permitted for parameter '{name}' of {} '{owner}'.",
        if constructor { "constructor" } else { "method" }
    )
}

/// Whether an unresolved call could give a `Void` expression to a non-null parameter. `Void` never unboxes to a
/// primitive and is not the `Class` `ArgumentCaptor.forClass` takes, which leaves `Optional.of` and Guava's methods,
/// reachable only when the run holds Guava.
fn void_may_matter(context: &Context, call: Node) -> bool {
    let name = call.child_by_field_name("name").map(|name| context.text(name));
    let receiver = call
        .child_by_field_name("object")
        .and_then(|object| context.resolver.receiver(object));
    let other_class = matches!(&receiver, Some(Receiver::Static(owner)) if owner != OPTIONAL);
    let optional_of = name == Some("of") && arguments(call).len() == 1 && !other_class;
    optional_of || context.resolver.index.holds_guava()
}

/// `NullnessUtils.hasDefinitelyNullBranch`.
fn null_branch(context: &Context, node: Node, voids: Voids) -> Know {
    let below = |inner| null_branch(context, inner, voids);
    let void = |node| match voids {
        Voids::Counted => void_valued(context, node),
        Voids::Ignored => Know::No,
    };
    match node.kind() {
        "null_literal" => Know::Yes,
        "parenthesized_expression" => node.named_child(0).map_or(Know::No, below),
        "cast_expression" => node.child_by_field_name("value").map_or(Know::No, below),
        "assignment_expression" => match (node.child_by_field_name("operator"), node.child_by_field_name("right")) {
            (Some(operator), Some(value)) if context.text(operator) == "=" => below(value),
            _ => Know::No,
        },
        "ternary_expression" => {
            let branches = [
                node.child_by_field_name("consequence"),
                node.child_by_field_name("alternative"),
            ];
            let found = branches
                .into_iter()
                .flatten()
                .fold(Know::No, |found, branch| found.or(below(branch)));
            found.or(Know::of(null_shape(context, node)))
        }
        "switch_expression" => switch_rules(node)
            .into_iter()
            .fold(Know::No, |found, value| found.or(below(value))),
        "method_invocation" => library_null(context, node).or(void(node)),
        "identifier" | "field_access" | "array_access" => void(node),
        _ => Know::No,
    }
}

/// `x == null ? x : ...` and `x != null ? ... : x`: `x` is known null in the branch. The checked expression and the
/// branch must be the same bare name, not wrapped in parentheses.
fn null_shape(context: &Context, ternary: Node) -> bool {
    let Some(condition) = ternary.child_by_field_name("condition").map(unparenthesized) else {
        return false;
    };
    if condition.kind() != "binary_expression" {
        return false;
    }
    let (Some(operator), Some(left), Some(right)) = (
        condition.child_by_field_name("operator"),
        condition.child_by_field_name("left"),
        condition.child_by_field_name("right"),
    ) else {
        return false;
    };
    let equal = match context.text(operator) {
        "==" => true,
        "!=" => false,
        _ => return false,
    };
    let checked = if right.kind() == "null_literal" {
        left
    } else if left.kind() == "null_literal" {
        right
    } else {
        return false;
    };
    let branch = ternary.child_by_field_name(if equal { "consequence" } else { "alternative" });
    checked.kind() == "identifier"
        && branch.is_some_and(|branch| branch.kind() == "identifier" && context.text(branch) == context.text(checked))
}

/// The value of each rule of a switch expression written `case ... -> value;`; block and throw rules have none.
fn switch_rules(switch: Node) -> Vec<Node> {
    let Some(body) = switch.child_by_field_name("body") else {
        return Vec::new();
    };
    named_children(body)
        .into_iter()
        .filter(|part| part.kind() == "switch_rule")
        .filter_map(|rule| {
            named_children(rule)
                .into_iter()
                .rfind(|part| part.kind() != "switch_label" && !part.kind().ends_with("comment"))
        })
        .filter(|body| body.kind() == "expression_statement")
        .filter_map(|body| body.named_child(0))
        .collect()
}

/// `Optional.orNull()`, `Optional.orElse(null)` and `Strings.emptyToNull(...)`.
fn library_null(context: &Context, call: Node) -> Know {
    let Some(name) = call.child_by_field_name("name").map(|name| context.text(name)) else {
        return Know::No;
    };
    let null_fallback = || {
        arguments(call)
            .first()
            .is_some_and(|first| first.kind() == "null_literal")
    };
    if !matches!(name, "orNull" | "orElse" | "emptyToNull") || (name == "orElse" && !null_fallback()) {
        return Know::No;
    }
    let Some(resolved) = context.resolver.resolve_call(call) else {
        return Know::Unsure;
    };
    let index = context.resolver.index;
    let below = |class: &str| {
        index.is_subtype(&resolved.declaring, class) || index.is_subtype(&resolved.receiver.name(), class)
    };
    Know::of(match name {
        "orNull" => !resolved.method.is_static && below(GUAVA_OPTIONAL),
        "orElse" => !resolved.method.is_static && below(OPTIONAL),
        _ => resolved.method.is_static && resolved.declaring == STRINGS,
    })
}

/// Whether the expression is of type `Void`, which Error Prone counts as null (`null` is the only value it has).
fn void_valued(context: &Context, node: Node) -> Know {
    match context.resolver.type_of(node) {
        Some(Type::Class(name, _)) => Know::of(name == VOID),
        Some(Type::Variable(name)) => match type_parameter(context.file, node, &name) {
            Some(declared) if !context.text(declared).contains("Void") => Know::No,
            _ => Know::Unsure,
        },
        Some(Type::Primitive(_) | Type::Array(_) | Type::Null) => Know::No,
        Some(Type::Wildcard | Type::Bounded(..)) | None => Know::Unsure,
    }
}

/// A constructor of a class that takes the enclosing instance first: an inner class that is not static.
fn has_extra_parameter(context: &Context, resolved: &Call) -> Know {
    if resolved.method.name != "<init>" {
        return Know::No;
    }
    let Some(info) = context.resolver.index.get(&resolved.declaring) else {
        return Know::Unsure;
    };
    if let Some(outer) = info.outer_instance {
        return Know::of(outer);
    }
    let Some(outer) = info
        .name
        .strip_prefix(&info.package)
        .map(|rest| rest.trim_start_matches('.'))
        .filter(|rest| rest.contains('.'))
    else {
        return Know::No;
    };
    let outer_class = info
        .name
        .strip_suffix(&format!(".{}", simple_name(outer)))
        .and_then(|name| context.resolver.index.get(name));
    let implicitly_static = info.is_interface
        || info.enum_constants.is_some()
        || info.record_components.is_some()
        || info.flags & (flag::STATIC | flag::ENUM | flag::RECORD) != 0;
    match outer_class {
        Some(outer_class) => Know::of(!implicitly_static && !outer_class.is_interface),
        None => Know::Unsure,
    }
}

/// `argumentMustBeNonNull`.
fn non_null_parameter(context: &Context, info: &ClassInfo, method: &Method, at: usize) -> Know {
    let Some(kind) = method.parameters.get(at) else {
        return Know::No;
    };
    if matches!(kind, Type::Primitive(_)) {
        return Know::Yes;
    }
    if (method.name == "of" && info.name == OPTIONAL) || (method.name == "forClass" && info.name == ARGUMENT_CAPTOR) {
        return Know::Yes;
    }
    if !trusted(&info.package) {
        return Know::No;
    }
    let full: &[String] = method.detail.parameter_annotations.get(at).map_or(&[], Vec::as_slice);
    let nullable_names: Vec<&String> = full.iter().filter(|name| nullable(simple_name(name))).collect();
    let bit = at < 64 && method.nullable_parameters >> at & 1 == 1;
    if (!nullable_names.is_empty() || bit) && full.iter().any(|name| non_null(simple_name(name))) {
        return Know::Unsure;
    }
    // On an array parameter Error Prone sees the annotations of the parameter itself: a declaration annotation, not a
    // type-use one, which sits on the element type.
    let applies = |name: &String| match (
        matches!(kind, Type::Array(_)),
        context.resolver.index.get(name).and_then(|info| info.targets),
    ) {
        (false, _) => Know::Yes,
        (true, Some(targets)) => {
            Know::of(targets & target::bit("TYPE_USE") == 0 || targets & target::bit("PARAMETER") != 0)
        }
        (true, None) => Know::Unsure,
    };
    let found = nullable_names
        .iter()
        .fold(Know::No, |found, name| found.or(applies(name)));
    // A mark the declaration annotations do not explain is a type annotation written inside the parameter's type.
    let marked_nullable = match (kind, found, bit) {
        (Type::Array(_), Know::No, true) if nullable_names.is_empty() => return Know::Unsure,
        _ => found == Know::Yes || (bit && nullable_names.is_empty()),
    };
    if found == Know::Unsure {
        return Know::Unsure;
    }
    if marked_nullable {
        return Know::No;
    }
    let from_class = match method.generic_parameters.get(at) {
        Some(Type::Variable(name)) => {
            let declared = info.type_parameters.iter().position(|(own, _)| own == name);
            let own = method
                .type_parameters
                .iter()
                .position(|own| own == name)
                .filter(|_| method.name != "<init>" || declared.is_none());
            let bound = own
                .and_then(|place| method.type_bounds.get(place))
                .or_else(|| declared.and_then(|place| info.type_parameters.get(place).map(|(_, bound)| bound)));
            if bound.is_none_or(|bound| bound.name() != "java.lang.Object") {
                return Know::Unsure;
            }
            own.is_none()
        }
        _ => false,
    };
    marked_by_trusted_scope(context, info, (!from_class).then_some(method))
}

fn mark(names: &[String]) -> Option<bool> {
    match (
        names.iter().any(|name| name == NULL_MARKED),
        names.iter().any(|name| name == NULL_UNMARKED),
    ) {
        (true, false) => Some(true),
        (false, true) => Some(false),
        _ => None,
    }
}

fn trusted(package: &str) -> bool {
    package == TRUSTED_PACKAGE
        || package
            .strip_prefix(TRUSTED_PACKAGE)
            .is_some_and(|rest| rest.starts_with('.'))
}

/// `enclosingAnnotationDefaultsNonTypeVariablesToNonNull` with the default `Nullness:Conservative`: from the method
/// outwards, the first element that is only `@NullUnmarked` says no, and the first that is only `@NullMarked` in a
/// trusted package says yes. A `@NullMarked` elsewhere is skipped.
fn marked_by_trusted_scope(context: &Context, class: &ClassInfo, method: Option<&Method>) -> Know {
    if let Some(found) = method.and_then(|method| mark(&method.detail.annotations))
        && (!found || trusted(&class.package))
    {
        return Know::of(found);
    }
    let index = context.resolver.index;
    let mut current = class.name.clone();
    loop {
        let Some(info) = index.get(&current) else {
            return Know::Unsure;
        };
        if let Some(found) = mark(&info.class_annotations)
            && (!found || trusted(&class.package))
        {
            return Know::of(found);
        }
        match current.rsplit_once('.') {
            Some((outer, _)) if outer.len() > class.package.len() => current = outer.to_string(),
            _ => break,
        }
    }
    let package = if class.package.is_empty() {
        "package-info".to_string()
    } else {
        format!("{}.package-info", class.package)
    };
    // A `package-info` read from a source file keeps only flags, by simple name; one from a class file lists the annotations.
    let marked = index
        .get(&package)
        .is_some_and(|info| match mark(&info.class_annotations) {
            Some(found) => found,
            None => {
                info.class_annotations.is_empty()
                    && info.flags & flag::NULL_MARKED != 0
                    && info.flags & flag::NULL_UNMARKED == 0
            }
        });
    Know::of(marked && trusted(&class.package))
}

/// `isExpectedExceptionContext`: from the call outwards, an `assertThrows` whose class argument is a supertype of
/// `NullPointerException`, or a `try` whose body holds the call and that catches `NullPointerException` or a supertype;
/// a class stops the search, and so does a `try` whose body does not hold the call.
fn expected_to_throw(context: &Context, call: Node) -> Know {
    let mut previous: Option<Node> = None;
    let mut current = Some(call);
    while let Some(at) = current {
        match at.kind() {
            "method_invocation"
                if at
                    .child_by_field_name("name")
                    .is_some_and(|name| context.text(name) == "assertThrows") =>
            {
                for argument in arguments(at) {
                    if matches!(argument.kind(), "lambda_expression" | "method_reference") {
                        continue;
                    }
                    match context.resolver.type_of(argument) {
                        Some(Type::Class(name, given)) if name == CLASS && !given.is_empty() => {
                            return throwable_of_npe(context, &given[0]);
                        }
                        Some(Type::Class(..) | Type::Primitive(_) | Type::Array(_)) => {}
                        _ => return Know::Unsure,
                    }
                }
            }
            "try_statement" | "try_with_resources_statement" => {
                if at.child_by_field_name("body").map(|body| body.id()) != previous.map(|node| node.id()) {
                    return Know::No;
                }
                for catch in children(at).into_iter().filter(|part| part.kind() == "catch_clause") {
                    if let Some(found) = caught(context, catch) {
                        return found;
                    }
                }
            }
            "class_declaration"
            | "interface_declaration"
            | "enum_declaration"
            | "record_declaration"
            | "annotation_type_declaration"
            | "class_body"
            | "enum_body"
            | "interface_body"
            | "annotation_type_body" => {
                return Know::No;
            }
            _ => {}
        }
        previous = Some(at);
        current = parent(at);
    }
    Know::No
}

fn throwable_of_npe(context: &Context, kind: &Type) -> Know {
    match kind {
        Type::Class(name, _) => Know::of(context.resolver.index.is_subtype(NULL_POINTER, name)),
        _ => Know::Unsure,
    }
}

/// Some answer when the catch clause decides the search: it catches `NullPointerException` (`Yes`), or the engine cannot
/// tell what it catches (`Unsure`); none when it catches something else.
fn caught(context: &Context, catch: Node) -> Option<Know> {
    let parameter = children(catch)
        .into_iter()
        .find(|part| part.kind() == "catch_formal_parameter")?;
    let written: Vec<Node> = children(parameter)
        .into_iter()
        .filter(|part| part.kind() == "catch_type")
        .flat_map(named_children)
        .filter(|part| !part.kind().ends_with("comment"))
        .collect();
    let [only] = written.as_slice() else {
        return Some(Know::Unsure);
    };
    match context.resolver.type_node(*only) {
        Some(kind @ Type::Class(..)) => Some(throwable_of_npe(context, &kind)).filter(|found| *found != Know::No),
        _ => Some(Know::Unsure),
    }
}
