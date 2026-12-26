//! SF_SWITCH_FALLTHROUGH, SF_SWITCH_NO_DEFAULT and the two SF_DEAD_STORE patterns. SpotBugs reads the compiled switch: a case falls through when
//! the instruction just before its code can run on into it, and the default is missing when the default jump
//! lands on code that the last case runs into and no jump goes past it. The cases are laid out the way javac
//! emits them (see the layout module). Each pattern is reported once per method.
use super::super::{Context, names, place};
use super::layout::{Last, Layout, State, final_break, is_default, statements};
use crate::engine::source::{children, named_children, parent};
use crate::java::types::expr::Binding;
use crate::java::types::model::Type;
use std::cell::RefCell;
use tree_sitter::Node;

/// A switch over an enum that names every constant: SpotBugs does not ask for a default.
fn covers_enum(context: &Context, node: Node, groups: &[Node]) -> bool {
    let Some(Type::Class(name, _)) = node
        .child_by_field_name("condition")
        .and_then(|condition| context.resolver.type_of(condition))
    else {
        return false;
    };
    let Some(count) = context.resolver.index.get(&name).and_then(|info| info.enum_constants) else {
        return false;
    };
    let mut named = std::collections::HashSet::new();
    for label in groups
        .iter()
        .flat_map(|group| children(*group))
        .filter(|part| part.kind() == "switch_label")
    {
        named.extend(
            named_children(label)
                .into_iter()
                .map(|constant| context.text(constant).to_string()),
        );
    }
    named.len() as u32 >= count
}

/// A switch over a type other than a number, a string or an enum: it matches patterns, and javac adds a default.
fn selects_objects(context: &Context, node: Node) -> bool {
    let Some(Type::Class(name, _)) = node
        .child_by_field_name("condition")
        .and_then(|condition| context.resolver.type_of(condition))
    else {
        return false;
    };
    let plain = matches!(
        name.as_str(),
        "java.lang.String" | "java.lang.Integer" | "java.lang.Character" | "java.lang.Short" | "java.lang.Byte"
    );
    !plain
        && context
            .resolver
            .index
            .get(&name)
            .is_some_and(|info| info.enum_constants.is_none())
}

/// Whether javac lays the switch out as a table with holes: the holes jump to the default, so SpotBugs counts it as a
/// case.
fn table_gaps(context: &Context, node: Node, groups: &[Node]) -> bool {
    let numeric = match node
        .child_by_field_name("condition")
        .and_then(|condition| context.resolver.type_of(condition))
    {
        Some(Type::Primitive(name)) => matches!(name, "int" | "char" | "short" | "byte"),
        Some(Type::Class(name, _)) => matches!(
            name.as_str(),
            "java.lang.Integer" | "java.lang.Character" | "java.lang.Short" | "java.lang.Byte"
        ),
        _ => false,
    };
    if !numeric {
        return false;
    }
    let mut values = Vec::new();
    let labels = groups
        .iter()
        .flat_map(|group| children(*group))
        .filter(|part| part.kind() == "switch_label");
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
    let (Some(low), Some(high)) = (values.iter().min(), values.iter().max()) else {
        return false;
    };
    let count = values.len() as i64;
    let table = 4 + (high - low + 1) + 3 * 3;
    let lookup = 3 + 2 * count + 3 * count;
    table <= lookup && high - low + 1 > count
}

/// A last `case null -> {}`: javac lays out no code for it, so its case lands right after the goto that ends the case
/// before it, which SpotBugs takes for a fall through.
fn empty_null_rule(context: &Context, group: Node) -> bool {
    let labels: Vec<Node> = children(group)
        .into_iter()
        .filter(|part| part.kind() == "switch_label")
        .flat_map(named_children)
        .collect();
    let body = named_children(group)
        .into_iter()
        .find(|part| part.kind() != "switch_label");
    group.kind() == "switch_rule"
        && labels.len() == 1
        && context.text(labels[0]) == "null"
        && body.is_some_and(|body| body.kind() == "block" && statements(body).is_empty())
}

fn statement_switch(node: Node) -> bool {
    parent(node).is_some_and(|holder| {
        matches!(
            holder.kind(),
            "block"
                | "constructor_body"
                | "switch_block_statement_group"
                | "labeled_statement"
                | "if_statement"
                | "while_statement"
                | "for_statement"
                | "enhanced_for_statement"
                | "do_statement"
        )
    })
}

/// One switch statement's falls (each falling case's last line), the stores a fall makes useless,
/// and the line a missing default would be reported at.
fn judge<'t>(context: &Context, node: Node<'t>) -> (Vec<usize>, Vec<Lost<'t>>, Option<usize>) {
    let Some(body) = node.child_by_field_name("body") else {
        return (Vec::new(), Vec::new(), None);
    };
    let groups: Vec<Node> = children(body)
        .into_iter()
        .filter(|part| matches!(part.kind(), "switch_block_statement_group" | "switch_rule"))
        .collect();
    let default = groups.iter().position(|group| is_default(*group));
    let targets = RefCell::new(Vec::new());
    let end = body.end_byte();
    let layout = Layout {
        context,
        final_break: final_break(body),
        end,
        targets: &targets,
    };
    let joined = default.map(|mut at| {
        while at > 0 && is_empty_case(groups[at - 1]) {
            at -= 1;
        }
        at
    });
    let ran = run_cases(&layout, &groups, joined);
    let silent = default.is_some_and(|at| {
        at + 1 == groups.len()
            && statements(groups[at])
                .iter()
                .all(|part| part.kind() == ";" || layout.final_break.contains(&part.id()))
    });
    let (before_default, target) = match joined {
        None => (ran.last, end),
        Some(_) if silent => (ran.before_default, end),
        Some(at) => (ran.before_default, groups[at].start_byte()),
    };
    let jumps = targets.into_inner();
    let reaches = match (jumps.iter().max(), before_default) {
        (None, Last::Runs(_) | Last::Back(_)) => true,
        (Some(furthest), Last::Runs(_)) => *furthest <= target,
        (Some(furthest), Last::Back(_)) => *furthest <= end && table_gaps(context, node, &groups),
        _ => false,
    };
    let missing = reaches
        && !has_patterns(&groups)
        && !selects_objects(context, node)
        && !(default.is_none() && covers_enum(context, node, &groups));
    let lost = lost_stores(context, &groups, &ran.falls_into);
    (ran.lines, lost, missing.then(|| context.line(node)))
}

/// A case with no code of its own.
fn is_empty_case(group: Node) -> bool {
    group.kind() == "switch_block_statement_group" && statements(group).is_empty()
}

fn has_patterns(groups: &[Node]) -> bool {
    groups
        .iter()
        .flat_map(|group| children(*group))
        .filter(|part| part.kind() == "switch_label")
        .flat_map(named_children)
        .any(|part| {
            matches!(
                part.kind(),
                "pattern" | "type_pattern" | "record_pattern" | "guard" | "null_literal"
            )
        })
}

/// How the cases of a `switch` follow each other.
struct Ran {
    /// The lines of the cases that run on into the next one, the default left out.
    lines: Vec<usize>,
    /// Whether the case before each case can run on into it, the jump to a default included.
    falls_into: Vec<bool>,
    /// How the code before the default ends.
    before_default: Last,
    last: Last,
}

/// Goes through the cases; `joined` is the first case that shares the code of the default.
fn run_cases(layout: &Layout, groups: &[Node], joined: Option<usize>) -> Ran {
    let mut ran = Ran {
        lines: Vec::new(),
        falls_into: vec![false; groups.len() + 1],
        before_default: Last::Start,
        last: Last::Start,
    };
    for (at, group) in groups.iter().enumerate() {
        let is_joined = at > 0 && joined == Some(at);
        if is_joined {
            ran.before_default = ran.last;
        }
        if let Last::Runs(line) | Last::Back(line) = ran.last
            && at > 0
            && !is_empty_case(groups[at - 1])
        {
            ran.falls_into[at] = true;
            ran.lines.extend((!is_joined).then_some(line));
        }
        let start = State {
            alive: true,
            pending: false,
            last: ran.last,
        };
        let is_before_null = at + 2 == groups.len() && empty_null_rule(layout.context, groups[at + 1]);
        ran.last = if joined.is_none() && is_before_null {
            ran.before_null_rule(layout, *group, start)
        } else {
            layout.group(*group, start, at + 1 == groups.len()).last
        };
    }
    ran
}

impl Ran {
    /// Goes through the case before the last one, when that is an empty one for `null`.
    fn before_null_rule(&mut self, layout: &Layout, group: Node, start: State) -> Last {
        let body = named_children(group)
            .into_iter()
            .find(|part| part.kind() != "switch_label");
        let after = body.map_or(start, |body| layout.statement(body, start));
        if let (true, Last::Runs(line) | Last::Back(line)) = (after.alive, after.last) {
            self.lines.push(line);
            let null_rule = self.falls_into.len() - 2;
            self.falls_into[null_rule] = true;
        }
        layout.jump(after, layout.end).last
    }
}

/// A field or a local variable a case stores to.
#[derive(Clone, PartialEq)]
enum Var {
    Field(String, String),
    Local(String),
}

/// A store a fall through makes useless: the statement that overwrites it (or the `throw` it falls into), the
/// variable, and whether the next case throws instead of overwriting.
struct Lost<'t> {
    at: Node<'t>,
    var: Var,
    to_throw: bool,
}

fn variable(context: &Context, node: Node) -> Option<Var> {
    match node.kind() {
        "identifier" => match context.resolver.binding(node, context.text(node)) {
            Some(Binding::Local(_)) => Some(Var::Local(context.text(node).to_string())),
            _ => super::super::observed::field_key(context, node).map(|(class, name)| Var::Field(class, name)),
        },
        "field_access" => super::super::observed::field_key(context, node).map(|(class, name)| Var::Field(class, name)),
        _ => None,
    }
}

fn plain_store<'t>(context: &Context, part: Node<'t>) -> Option<Node<'t>> {
    part.named_child(0).filter(|inner| {
        part.kind() == "expression_statement"
            && inner.kind() == "assignment_expression"
            && inner
                .child_by_field_name("operator")
                .is_some_and(|op| context.text(op) == "=")
    })
}

/// The variable an expression statement stores to: an assignment of any kind, or `++` and `--`.
fn stored_by(context: &Context, part: Node) -> Option<Var> {
    let expression = part.named_child(0).filter(|_| part.kind() == "expression_statement")?;
    match expression.kind() {
        "assignment_expression" => variable(context, expression.child_by_field_name("left")?),
        "update_expression" => variable(context, crate::java::types::expr::unwrap(expression.named_child(0)?)),
        _ => None,
    }
}

/// The variables a statement stores to on a path that goes on to the end of the case. A block with a jump out of the
/// case (`return`, `throw`, and `break` or `continue` outside a loop) never reaches the end, so its stores are left
/// out; code in a loop, an `if` or a `try` counts. A nested switch and a lambda are not looked into.
fn reaching_stores(context: &Context, node: Node, in_loop: bool, out: &mut Vec<Var>) {
    match node.kind() {
        "expression_statement" => out.extend(stored_by(context, node)),
        "block" | "switch_block_statement_group" | "switch_rule" => {
            let parts = statements(node);
            let top = node.kind() != "block";
            let leaves = |part: &Node| match part.kind() {
                "return_statement" | "throw_statement" | "yield_statement" => true,
                "break_statement" | "continue_statement" => !in_loop,
                _ => false,
            };
            if top || !parts.iter().any(leaves) {
                for part in parts {
                    reaching_stores(context, part, in_loop, out);
                }
            }
        }
        "if_statement" => {
            for part in named_children(node).into_iter().skip(1) {
                reaching_stores(context, part, in_loop, out);
            }
        }
        "while_statement" | "for_statement" | "enhanced_for_statement" | "do_statement" => {
            if let Some(body) = node.child_by_field_name("body") {
                reaching_stores(context, body, true, out);
            }
        }
        "labeled_statement"
        | "synchronized_statement"
        | "try_statement"
        | "try_with_resources_statement"
        | "catch_clause"
        | "finally_clause" => {
            for part in named_children(node).into_iter().filter(|part| {
                matches!(
                    part.kind(),
                    "block" | "catch_clause" | "finally_clause" | "expression_statement" | "if_statement"
                )
            }) {
                reaching_stores(context, part, in_loop, out);
            }
        }
        _ => {}
    }
}

fn stored_vars(context: &Context, group: Node) -> Vec<Var> {
    let mut out = Vec::new();
    reaching_stores(context, group, false, &mut out);
    out
}

/// Drops the variables an expression reads from the stores still waiting for one.
fn read_by(context: &Context, node: Node, pending: &mut Vec<Var>) {
    crate::engine::source::walk(node, |inner| {
        if matches!(inner.kind(), "identifier" | "field_access")
            && let Some(var) = variable(context, inner)
        {
            pending.retain(|stored| *stored != var);
        }
    });
}

/// The stores a case falls into overwrite, or lose to a `throw`, before anything reads them. A store lives on through
/// the cases that fall through one after the other, so a case that neither reads nor stores it does not save it.
/// SpotBugs reports a lost field only when it is overwritten; a throw loses only locals.
fn lost_stores<'t>(context: &Context, groups: &[Node<'t>], falls_into: &[bool]) -> Vec<Lost<'t>> {
    let mut lost = Vec::new();
    let mut carried: Vec<Var> = Vec::new();
    for (at, group) in groups.iter().enumerate() {
        let parts = statements(*group);
        if parts.is_empty() && group.kind() == "switch_block_statement_group" {
            continue;
        }
        let mut pending = std::mem::take(&mut carried);
        for part in &parts {
            if let Some(assignment) = plain_store(context, *part) {
                let left = assignment.child_by_field_name("left");
                if let Some(value) = assignment.child_by_field_name("right") {
                    read_by(context, value, &mut pending);
                }
                if let Some(left) = left.filter(|left| !matches!(left.kind(), "identifier" | "field_access")) {
                    read_by(context, left, &mut pending);
                }
                if let Some(var) = left.and_then(|left| variable(context, left))
                    && pending.contains(&var)
                {
                    pending.retain(|stored| *stored != var);
                    lost.push(Lost {
                        at: assignment,
                        var,
                        to_throw: false,
                    });
                }
                continue;
            }
            read_by(context, *part, &mut pending);
            if part.kind() == "throw_statement" {
                lost.extend(
                    pending
                        .drain(..)
                        .filter(|var| matches!(var, Var::Local(_)))
                        .map(|var| Lost {
                            at: *part,
                            var,
                            to_throw: true,
                        }),
                );
            }
        }
        if falls_into.get(at + 1).copied().unwrap_or(false) {
            for var in stored_vars(context, *group) {
                if !pending.contains(&var) {
                    pending.push(var);
                }
            }
            carried = pending;
        }
    }
    lost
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
    let body = member.child_by_field_name("body").or_else(|| {
        children(member)
            .into_iter()
            .find(|part| matches!(part.kind(), "block" | "constructor_body"))
    });
    if let Some(body) = body {
        if matches!(
            member.kind(),
            "constructor_declaration" | "compact_constructor_declaration"
        ) && !delegates_to_this(context, body)
        {
            if !has_explicit_ctor_invocation(body) {
                let header = member.child_by_field_name("name").unwrap_or(member);
                record(context.line(header));
            }
            if let Some(class_body) = parent(member) {
                collect_instance_initializers(context, class_body, &mut record);
            }
        } else if member.kind() == "static_initializer"
            && let Some(class_body) = parent(member)
        {
            collect_static_initializers(context, class_body, member.start_byte(), &mut record);
        }
        collect_code_lines(context, body, switch.start_byte(), &mut record);
    }
    prev.is_some_and(|line| start_line - line > 5)
}

fn has_explicit_ctor_invocation(body: Node) -> bool {
    statements(body)
        .first()
        .is_some_and(|first| first.kind() == "explicit_constructor_invocation")
}

fn delegates_to_this(context: &Context, body: Node) -> bool {
    statements(body).first().is_some_and(|first| {
        first.kind() == "explicit_constructor_invocation"
            && first
                .child_by_field_name("constructor")
                .is_some_and(|ctor| context.text(ctor) == "this")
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
                for decl in children(member)
                    .into_iter()
                    .filter(|part| part.kind() == "variable_declarator")
                {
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

fn collect_static_initializers(
    context: &Context,
    class_body: Node,
    before_byte: usize,
    record: &mut impl FnMut(usize),
) {
    let members = named_children(class_body);
    for member in members
        .into_iter()
        .take_while(|member| member.start_byte() < before_byte)
    {
        match member.kind() {
            "field_declaration" if has_modifier(context, member, "static") => {
                let is_final = has_modifier(context, member, "final");
                for declarator in children(member) {
                    if let Some(value) = declarator
                        .child_by_field_name("value")
                        .filter(|value| declarator.kind() == "variable_declarator" && !(is_final && is_literal(*value)))
                    {
                        record(context.line(declarator));
                        collect_expr_lines(context, value, usize::MAX, record);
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

fn is_literal(value: Node) -> bool {
    matches!(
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
    )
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
            for decl in children(node)
                .into_iter()
                .filter(|part| part.kind() == "variable_declarator")
            {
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
            for child in named_children(node)
                .into_iter()
                .filter(|part| part.kind() != "identifier")
            {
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
    let mut lost: Vec<Lost> = Vec::new();
    let mut missing: Option<usize> = None;
    for node in nodes
        .iter()
        .filter(|node| node.kind() == "switch_expression" && statement_switch(**node))
    {
        let (fall, stores, absent) = judge(context, *node);
        falls.extend(fall);
        lost.extend(stores);
        let absent = absent.filter(|&line| !preceding_line_gap(context, member, *node, line));
        missing = missing.or(absent);
    }
    if let Some(line) = falls.first().copied().filter(|_| falls.len() < 4 || !lost.is_empty()) {
        let message = format!("Switch statement found in {label} where one case falls through to the next case");
        context.report_placed(
            "SF_SWITCH_FALLTHROUGH",
            member,
            line,
            message,
            super::super::place::function(label),
            2,
        );
    }
    // SpotBugs keeps one finding for a variable in a method, and the first one found.
    let mut seen: Vec<(bool, &Var)> = Vec::new();
    for store in &lost {
        if seen.contains(&(store.to_throw, &store.var)) {
            continue;
        }
        seen.push((store.to_throw, &store.var));
        let (name, place) = match &store.var {
            Var::Field(class, field) => {
                let binary = names::binary(context, class);
                (
                    format!("{}.{field}", binary.rsplit('.').next().unwrap_or(&binary)),
                    place::member(context, class, field),
                )
            }
            Var::Local(name) => (name.clone(), place::variable(label, name)),
        };
        let (pattern, how) = if store.to_throw {
            (
                "SF_DEAD_STORE_DUE_TO_SWITCH_FALLTHROUGH_TO_THROW",
                "lost here due to switch statement fall through to throw",
            )
        } else {
            (
                "SF_DEAD_STORE_DUE_TO_SWITCH_FALLTHROUGH",
                "overwritten here due to switch statement fall through",
            )
        };
        let message = format!("Value of {name} from previous case is {how}");
        context.report_placed(pattern, store.at, context.line(store.at), message, place, 1);
    }
    if let Some(line) = missing {
        let message = format!("Switch statement found in {label} where default case is missing");
        context.report_placed(
            "SF_SWITCH_NO_DEFAULT",
            member,
            line,
            message,
            super::super::place::function(label),
            2,
        );
    }
}
