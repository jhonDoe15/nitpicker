//! SF_SWITCH_FALLTHROUGH and SF_SWITCH_NO_DEFAULT. SpotBugs reads the compiled switch: a case falls through when
//! the instruction just before its code can run on into it, and the default is missing when the default jump
//! lands on code that the last case runs into and no jump goes past it. The cases are laid out the way javac
//! emits them (see the layout module). Each pattern is reported once per method.
use super::super::Context;
use super::layout::{Last, Layout, State, final_break, is_default, statements};
use crate::engine::source::{children, named_children, parent};
use crate::java::types::model::Type;
use std::cell::RefCell;
use tree_sitter::Node;

/// A switch over an enum that names every constant: SpotBugs does not ask for a default.
fn covers_enum(context: &Context, node: Node, groups: &[Node]) -> bool {
    let Some(Type::Class(name, _)) = node.child_by_field_name("condition").and_then(|condition| context.resolver.type_of(condition)) else { return false };
    let Some(count) = context.resolver.index.get(&name).and_then(|info| info.enum_constants) else { return false };
    let mut named = std::collections::HashSet::new();
    for label in groups.iter().flat_map(|group| children(*group)).filter(|part| part.kind() == "switch_label") {
        named.extend(named_children(label).into_iter().map(|constant| context.text(constant).to_string()));
    }
    named.len() as u32 >= count
}

/// A switch over a type other than a number, a string or an enum: it matches patterns, and javac adds a default.
fn selects_objects(context: &Context, node: Node) -> bool {
    let Some(Type::Class(name, _)) = node.child_by_field_name("condition").and_then(|condition| context.resolver.type_of(condition)) else { return false };
    let plain = matches!(name.as_str(), "java.lang.String" | "java.lang.Integer" | "java.lang.Character" | "java.lang.Short" | "java.lang.Byte");
    !plain && context.resolver.index.get(&name).is_some_and(|info| info.enum_constants.is_none())
}

/// Whether javac lays the switch out as a table with holes: the holes jump to the default, so SpotBugs counts it as a case.
fn table_gaps(context: &Context, node: Node, groups: &[Node]) -> bool {
    let numeric = match node.child_by_field_name("condition").and_then(|condition| context.resolver.type_of(condition)) {
        Some(Type::Primitive(name)) => matches!(name, "int" | "char" | "short" | "byte"),
        Some(Type::Class(name, _)) => matches!(name.as_str(), "java.lang.Integer" | "java.lang.Character" | "java.lang.Short" | "java.lang.Byte"),
        _ => false,
    };
    if !numeric {
        return false;
    }
    let mut values = Vec::new();
    let labels = groups.iter().flat_map(|group| children(*group)).filter(|part| part.kind() == "switch_label");
    for value in labels.flat_map(named_children) {
        let known = crate::java::types::project::integer_value(context.file, value).or_else(|| {
            let name = match value.kind() {
                "identifier" => value,
                "field_access" => value.child_by_field_name("field")?,
                _ => return None,
            };
            context.numbers.get(context.text(name)).copied().flatten()
        });
        match known {
            Some(number) => values.push(number),
            None => return false,
        }
    }
    let (Some(low), Some(high)) = (values.iter().min(), values.iter().max()) else { return false };
    let count = values.len() as i64;
    let table = 4 + (high - low + 1) + 3 * 3;
    let lookup = 3 + 2 * count + 3 * count;
    table <= lookup && high - low + 1 > count
}

/// A last `case null -> {}`: javac lays out no code for it, so its case lands right after the goto that ends the case
/// before it, which SpotBugs takes for a fall through.
fn empty_null_rule(context: &Context, group: Node) -> bool {
    let labels: Vec<Node> = children(group).into_iter().filter(|part| part.kind() == "switch_label").flat_map(named_children).collect();
    let body = named_children(group).into_iter().find(|part| part.kind() != "switch_label");
    group.kind() == "switch_rule"
        && labels.len() == 1
        && context.text(labels[0]) == "null"
        && body.is_some_and(|body| body.kind() == "block" && statements(body).is_empty())
}

fn statement_switch(node: Node) -> bool {
    parent(node).is_some_and(|holder| {
        matches!(
            holder.kind(),
            "block" | "constructor_body" | "switch_block_statement_group" | "labeled_statement" | "if_statement" | "while_statement" | "for_statement"
                | "enhanced_for_statement" | "do_statement"
        )
    })
}

/// One switch statement's falls (each falling case's last line), whether a fall stores a field the next case overwrites,
/// and the line a missing default would be reported at.
fn judge(context: &Context, node: Node) -> (Vec<usize>, bool, Option<usize>) {
    let Some(body) = node.child_by_field_name("body") else { return (Vec::new(), false, None) };
    let groups: Vec<Node> = children(body).into_iter().filter(|part| matches!(part.kind(), "switch_block_statement_group" | "switch_rule")).collect();
    let patterns = groups.iter().flat_map(|group| children(*group)).filter(|part| part.kind() == "switch_label").any(|label| {
        named_children(label).iter().any(|part| matches!(part.kind(), "pattern" | "type_pattern" | "record_pattern" | "guard" | "null_literal"))
    });
    let patterns = patterns || selects_objects(context, node);
    let default = groups.iter().position(|group| is_default(*group));
    let empty = |at: usize| groups[at].kind() == "switch_block_statement_group" && statements(groups[at]).is_empty();
    let joined = default.map(|mut at| {
        while at > 0 && empty(at - 1) {
            at -= 1;
        }
        at
    });
    let targets = RefCell::new(Vec::new());
    let end = body.end_byte();
    let layout = Layout { context, final_break: final_break(body), end, targets: &targets };
    let mut state = State { last: Last::Start, alive: true, pending: false };
    let mut falls = Vec::new();
    let mut before_default = None;
    for (at, group) in groups.iter().enumerate() {
        if at > 0 {
            if Some(at) == joined {
                before_default = Some(state.last);
            } else if empty(at - 1) {
            } else if let Last::Runs(line) | Last::Back(line) = state.last {
                falls.push((line, at));
            }
        }
        state = State { alive: true, pending: false, ..state };
        if default.is_none() && at + 2 == groups.len() && empty_null_rule(context, groups[at + 1]) {
            let body = named_children(*group).into_iter().find(|part| part.kind() != "switch_label");
            let after = body.map_or(state, |body| layout.statement(body, state));
            if let (true, Last::Runs(line) | Last::Back(line)) = (after.alive, after.last) {
                falls.push((line, at + 1));
            }
            state = layout.jump(after, end);
            continue;
        }
        state = layout.group(*group, state, at + 1 == groups.len());
    }
    let silent = default.is_some_and(|at| {
        at + 1 == groups.len() && statements(groups[at]).iter().all(|part| part.kind() == ";" || layout.final_break.contains(&part.id()))
    });
    let (before_default, target) = match default {
        Some(_) if silent => (before_default.unwrap_or(Last::Start), end),
        Some(_) => match joined {
            Some(0) | None => (Last::Start, groups[0].start_byte()),
            Some(at) => (before_default.unwrap_or(Last::Start), groups[at].start_byte()),
        },
        None => (state.last, end),
    };
    let jumps = targets.into_inner();
    let reaches = match jumps.iter().max() {
        None => matches!(before_default, Last::Runs(_) | Last::Back(_)),
        Some(furthest) => match before_default {
            Last::Runs(_) => *furthest <= target,
            Last::Back(_) => *furthest <= end && table_gaps(context, node, &groups),
            _ => false,
        },
    };
    let missing = reaches && !patterns && !(default.is_none() && covers_enum(context, node, &groups));
    let dead = falls.iter().any(|(_, at)| overwritten(context, groups[at - 1], groups[*at]));
    (falls.iter().map(|(line, _)| *line).collect(), dead, missing.then(|| context.line(node)))
}

/// The fields a case gives a value with a plain `=` statement.
fn stored_fields(context: &Context, group: Node) -> Vec<(String, String)> {
    statements(group)
        .into_iter()
        .filter(|part| part.kind() == "expression_statement")
        .filter_map(|part| part.named_child(0))
        .filter(|assignment| assignment.kind() == "assignment_expression" && assignment.child_by_field_name("operator").is_some_and(|op| context.text(op) == "="))
        .filter_map(|assignment| super::super::observed::field_key(context, assignment.child_by_field_name("left")?))
        .collect()
}

/// Whether a field the falling case stores is stored again by the next case before anything reads it: SpotBugs
/// then reports the fall through with high priority, however many cases fall through.
fn overwritten(context: &Context, from: Node, into: Node) -> bool {
    let stored = stored_fields(context, from);
    if stored.is_empty() {
        return false;
    }
    let mut read: Vec<(String, String)> = Vec::new();
    for part in statements(into) {
        let assignment = part.named_child(0).filter(|inner| part.kind() == "expression_statement" && inner.kind() == "assignment_expression");
        if let Some(assignment) = assignment.filter(|inner| inner.child_by_field_name("operator").is_some_and(|op| context.text(op) == "=")) {
            let mut used = Vec::new();
            if let Some(value) = assignment.child_by_field_name("right") {
                crate::engine::source::walk(value, |inner| used.extend(super::super::observed::field_key(context, inner)));
            }
            read.extend(used);
            let target = assignment.child_by_field_name("left").and_then(|left| super::super::observed::field_key(context, left));
            if target.is_some_and(|target| stored.contains(&target) && !read.contains(&target)) {
                return true;
            }
            continue;
        }
        crate::engine::source::walk(part, |inner| read.extend(super::super::observed::field_key(context, inner)));
    }
    false
}

/// SpotBugs' `SwitchFallthrough.foundSwitchNoDefault` skips `SF_SWITCH_NO_DEFAULT` when the nearest
/// preceding line in the method's `LineNumberTable` (with `startPC < switchPC`) is more than 5 lines
/// before the switch. In a non-delegating constructor, javac emits `super()` and all instance field
/// initializers and initializer blocks before the constructor body.
fn preceding_line_gap(context: &Context, member: Node, switch: Node, start_line: usize) -> bool {
    let mut prev: Option<usize> = None;
    let mut record = |line: usize| {
        if line < start_line && prev.is_none_or(|best| line > best) {
            prev = Some(line);
        }
    };
    let body = member
        .child_by_field_name("body")
        .or_else(|| children(member).into_iter().find(|part| matches!(part.kind(), "block" | "constructor_body")));
    if let Some(body) = body {
        if matches!(member.kind(), "constructor_declaration" | "compact_constructor_declaration")
            && !delegates_to_this(context, body)
        {
            if !has_explicit_ctor_invocation(body) {
                let header = member.child_by_field_name("name").unwrap_or(member);
                record(context.line(header));
            }
            if let Some(class_body) = parent(member) {
                collect_instance_initializers(context, class_body, &mut record);
            }
        } else if member.kind() == "static_initializer" {
            if let Some(class_body) = parent(member) {
                collect_static_initializers(context, class_body, member.start_byte(), &mut record);
            }
        }
        collect_code_lines(context, body, switch.start_byte(), &mut record);
    }
    prev.is_some_and(|line| start_line - line > 5)
}

fn has_explicit_ctor_invocation(body: Node) -> bool {
    statements(body).first().is_some_and(|first| first.kind() == "explicit_constructor_invocation")
}

fn delegates_to_this(context: &Context, body: Node) -> bool {
    statements(body).first().is_some_and(|first| {
        first.kind() == "explicit_constructor_invocation"
            && first.child_by_field_name("constructor").is_some_and(|ctor| context.text(ctor) == "this")
    })
}

fn has_modifier(context: &Context, node: Node, wanted: &str) -> bool {
    children(node)
        .into_iter()
        .filter(|part| part.kind() == "modifiers")
        .flat_map(children)
        .any(|part| context.text(part) == wanted)
}

fn collect_instance_initializers(context: &Context, class_body: Node, record: &mut impl FnMut(usize)) {
    for member in named_children(class_body) {
        match member.kind() {
            "field_declaration" if !has_modifier(context, member, "static") => {
                for decl in children(member).into_iter().filter(|part| part.kind() == "variable_declarator") {
                    if let Some(value) = decl.child_by_field_name("value") {
                        record(context.line(decl));
                        collect_expr_lines(context, value, usize::MAX, record);
                    }
                }
            }
            "block" => collect_code_lines(context, member, usize::MAX, record),
            _ => {}
        }
    }
}

fn collect_static_initializers(context: &Context, class_body: Node, before_byte: usize, record: &mut impl FnMut(usize)) {
    for member in named_children(class_body) {
        if member.start_byte() >= before_byte {
            break;
        }
        match member.kind() {
            "field_declaration" if has_modifier(context, member, "static") => {
                let is_final = has_modifier(context, member, "final");
                for decl in children(member).into_iter().filter(|part| part.kind() == "variable_declarator") {
                    if let Some(value) = decl.child_by_field_name("value") {
                        let constant = is_final
                            && matches!(
                                value.kind(),
                                "decimal_integer_literal"
                                    | "hex_integer_literal"
                                    | "octal_integer_literal"
                                    | "binary_integer_literal"
                                    | "decimal_floating_point_literal"
                                    | "hex_floating_point_literal"
                                    | "true"
                                    | "false"
                                    | "character_literal"
                                    | "string_literal"
                            );
                        if !constant {
                            record(context.line(decl));
                            collect_expr_lines(context, value, usize::MAX, record);
                        }
                    }
                }
            }
            "static_initializer" => {
                if let Some(body) = children(member).into_iter().find(|part| part.kind() == "block") {
                    collect_code_lines(context, body, usize::MAX, record);
                }
            }
            _ => {}
        }
    }
}

fn collect_code_lines(context: &Context, node: Node, before_byte: usize, record: &mut impl FnMut(usize)) {
    if node.start_byte() >= before_byte {
        return;
    }
    match node.kind() {
        "line_comment"
        | "block_comment"
        | ";"
        | "switch_label"
        | "local_class_declaration"
        | "class_declaration"
        | "record_declaration"
        | "interface_declaration"
        | "enum_declaration"
        | "annotation_type_declaration"
        | "class_body"
        | "lambda_expression" => {}
        "local_variable_declaration" => {
            for decl in children(node).into_iter().filter(|part| part.kind() == "variable_declarator") {
                if decl.start_byte() >= before_byte {
                    break;
                }
                if let Some(value) = decl.child_by_field_name("value") {
                    record(context.line(decl));
                    collect_expr_lines(context, value, before_byte, record);
                }
            }
        }
        "labeled_statement" => {
            for child in named_children(node).into_iter().filter(|part| part.kind() != "identifier") {
                collect_code_lines(context, child, before_byte, record);
            }
        }
        "do_statement" => {
            if let Some(body) = node.child_by_field_name("body") {
                collect_code_lines(context, body, before_byte, record);
            }
        }
        "block"
        | "constructor_body"
        | "switch_block"
        | "switch_block_statement_group"
        | "switch_rule"
        | "try_statement"
        | "try_with_resources_statement"
        | "finally_clause"
        | "resource_specification" => {
            for child in named_children(node) {
                collect_code_lines(context, child, before_byte, record);
            }
        }
        "catch_clause" => {
            record(context.line(node));
            if let Some(body) = node.child_by_field_name("body") {
                collect_code_lines(context, body, before_byte, record);
            }
        }
        "resource" => {
            record(context.line(node));
            if let Some(value) = node.child_by_field_name("value") {
                collect_expr_lines(context, value, before_byte, record);
            }
        }
        "if_statement"
        | "while_statement"
        | "for_statement"
        | "enhanced_for_statement"
        | "switch_expression"
        | "synchronized_statement" => {
            record(context.line(node));
            for child in named_children(node) {
                collect_code_lines(context, child, before_byte, record);
            }
        }
        "expression_statement"
        | "explicit_constructor_invocation"
        | "assert_statement"
        | "return_statement"
        | "throw_statement"
        | "yield_statement"
        | "break_statement"
        | "continue_statement" => {
            record(context.line(node));
            collect_expr_lines(context, node, before_byte, record);
        }
        _ => collect_expr_lines(context, node, before_byte, record),
    }
}

fn collect_expr_lines(context: &Context, node: Node, before_byte: usize, record: &mut impl FnMut(usize)) {
    if node.start_byte() >= before_byte {
        return;
    }
    if matches!(
        node.kind(),
        "line_comment"
            | "block_comment"
            | "class_body"
            | "lambda_expression"
            | "class_declaration"
            | "record_declaration"
            | "interface_declaration"
            | "enum_declaration"
            | "annotation_type_declaration"
            | "local_class_declaration"
    ) {
        return;
    }
    record(context.line(node));
    for child in named_children(node) {
        collect_expr_lines(context, child, before_byte, record);
    }
}

pub fn check(context: &Context, member: Node, nodes: &[Node], label: &str) {
    let mut falls: Vec<usize> = Vec::new();
    let mut dead = false;
    let mut missing: Option<usize> = None;
    for node in nodes.iter().filter(|node| node.kind() == "switch_expression" && statement_switch(**node)) {
        let (fall, overwrites, absent) = judge(context, *node);
        falls.extend(fall);
        dead |= overwrites;
        let absent = absent.filter(|&line| !preceding_line_gap(context, member, *node, line));
        missing = missing.or(absent);
    }
    if let Some(line) = falls.first().copied().filter(|_| falls.len() < 4 || dead) {
        let message = format!("Switch statement found in {label} where one case falls through to the next case");
        context.report_placed("SF_SWITCH_FALLTHROUGH", member, line, message, super::super::place::function(label), 2);
    }
    if let Some(line) = missing {
        let message = format!("Switch statement found in {label} where default case is missing");
        context.report_placed("SF_SWITCH_NO_DEFAULT", member, line, message, super::super::place::function(label), 2);
    }
}
