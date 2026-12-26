//! The singleton patterns: a class that keeps one instance of itself in a static field and hands it out from a
//! public static method. SING_SINGLETON_HAS_NONPRIVATE_CONSTRUCTOR, SING_SINGLETON_IMPLEMENTS_SERIALIZABLE,
//! SING_SINGLETON_IMPLEMENTS_CLONEABLE, SING_SINGLETON_INDIRECTLY_IMPLEMENTS_CLONEABLE,
//! SING_SINGLETON_IMPLEMENTS_CLONE_METHOD and SING_SINGLETON_GETTER_NOT_SYNCHRONIZED.
use super::super::{Context, names, place};
use super::instances::{Held, Method, creates, own_code};
use super::{Shape, lines};
use crate::engine::source::{children, named_children};
use crate::java::helpers::{declarators, has_modifier};
use crate::java::types::compiled::ACC_PRIVATE;
use std::collections::HashSet;
use tree_sitter::Node;

pub const PATTERNS: &[&str] = &[
    "SING_SINGLETON_HAS_NONPRIVATE_CONSTRUCTOR",
    "SING_SINGLETON_IMPLEMENTS_SERIALIZABLE",
    "SING_SINGLETON_IMPLEMENTS_CLONEABLE",
    "SING_SINGLETON_INDIRECTLY_IMPLEMENTS_CLONEABLE",
    "SING_SINGLETON_IMPLEMENTS_CLONE_METHOD",
    "SING_SINGLETON_GETTER_NOT_SYNCHRONIZED",
];

struct Getter<'t> {
    declaration: Node<'t>,
    field: String,
    lazy: bool,
    eager: bool,
}

pub fn check(context: &Context, shape: &Shape) {
    if shape.class.kind() != "class_declaration" || !context.wants(PATTERNS) || shape.statics.is_empty() {
        return;
    }
    let mut created: Vec<String> = Vec::new();
    for member in &shape.members {
        match member.kind() {
            "field_declaration" if has_modifier(*member, "static") => {
                for declarator in declarators(*member) {
                    let name = declarator
                        .child_by_field_name("name")
                        .map(|name| context.text(name).to_string());
                    if declarator
                        .child_by_field_name("value")
                        .is_some_and(|value| creates(context, shape, value))
                    {
                        created.extend(name);
                    }
                }
            }
            "static_initializer" => created.extend(Method::of(context, *member).creations(context, shape)),
            _ => {}
        }
    }
    let mut returning = Vec::new();
    let mut cancelled = false;
    for member in shape
        .members
        .iter()
        .filter(|member| member.kind() == "method_declaration" && has_modifier(**member, "static"))
    {
        let method = Method::of(context, *member);
        let returned = method.returned(context, shape);
        let own_result = member
            .child_by_field_name("type")
            .and_then(|written| context.resolver.type_node(written))
            .is_some_and(|kind| kind.erased().name() == shape.own);
        if !has_modifier(*member, "private") && own_result && returned.contains(&Held::Created) {
            cancelled = true;
        }
        if !has_modifier(*member, "public") {
            continue;
        }
        let inside = method.creations(context, shape);
        for held in returned {
            if let Held::Field(field) = held {
                let lazy = inside.contains(&field) && method.creates_when_null(context, shape, &field);
                returning.push(Getter {
                    declaration: *member,
                    eager: created.contains(&field),
                    field,
                    lazy,
                });
            }
        }
    }
    let lazily: HashSet<String> = returning
        .iter()
        .filter(|getter| getter.lazy)
        .map(|getter| getter.field.clone())
        .collect();
    let getters: Vec<Getter> = returning
        .into_iter()
        .filter(|getter| getter.eager || lazily.contains(&getter.field))
        .collect();
    if cancelled || getters.is_empty() {
        return;
    }
    report(context, shape, &getters, &created);
}

fn report(context: &Context, shape: &Shape, getters: &[Getter], created: &[String]) {
    let binary = names::binary(context, &shape.own);
    let creates = ["constructor_declaration", "compact_constructor_declaration"];
    let constructors: Vec<Node> = shape
        .members
        .iter()
        .copied()
        .filter(|member| creates.contains(&member.kind()))
        .collect();
    if let Some(written) = super::super::lombok::compiled(context, &shape.own) {
        let first = written
            .methods
            .iter()
            .find(|method| method.name == "<init>" && method.access & ACC_PRIVATE == 0);
        match first {
            None => return report_rest(context, shape, getters, created),
            Some(method) if method.generated => {
                let label = super::super::lombok::label(context, &shape.own, method);
                if let Some(line) = method.entry_line {
                    let message =
                        format!("Class ({binary}) using singleton design pattern has non-private constructor.");
                    context.report_listed(
                        "SING_SINGLETON_HAS_NONPRIVATE_CONSTRUCTOR",
                        shape.class,
                        line,
                        message,
                        place::function(&label),
                        2,
                        vec![binary.clone()],
                    );
                }
                return report_rest(context, shape, getters, created);
            }
            Some(_) => {}
        }
    }
    let open = if constructors.is_empty() {
        let line = shape
            .class
            .child_by_field_name("name")
            .map(|name| context.line(name))
            .filter(|_| !has_modifier(shape.class, "private"));
        line.map(|line| (shape.class, line))
    } else {
        let first = constructors
            .iter()
            .copied()
            .find(|constructor| !has_modifier(*constructor, "private"));
        first.and_then(|constructor| Some((constructor, lines::constructor_start(context, constructor)?)))
    };
    let label = open.and_then(|(at, _)| super::super::statements::member_label(context, &shape.own, shape.class, at));
    if let (Some((at, line)), Some(label)) = (open, label) {
        let message = format!("Class ({binary}) using singleton design pattern has non-private constructor.");
        context.report_listed(
            "SING_SINGLETON_HAS_NONPRIVATE_CONSTRUCTOR",
            at,
            line,
            message,
            place::function(&label),
            2,
            vec![binary.clone()],
        );
    }
    report_rest(context, shape, getters, created);
}

fn report_rest(context: &Context, shape: &Shape, getters: &[Getter], created: &[String]) {
    if let Some(first) = shape.first_line {
        let index = context.resolver.index;
        if index.is_subtype_seen(&shape.own, "java.io.Serializable") {
            report_class(
                context,
                shape,
                ("SING_SINGLETON_IMPLEMENTS_SERIALIZABLE", first),
                "directly or indirectly implements Serializable interface.",
            );
        }
        report_cloneable(context, shape, first);
    }
    report_getter(context, shape, getters, created);
}

/// Reports something on the line of the class.
fn report_class(context: &Context, shape: &Shape, (pattern, line): (&'static str, usize), problem: &str) {
    let binary = names::binary(context, &shape.own);
    context.report_listed(
        pattern,
        shape.class,
        line,
        format!("Class ({binary}) using singleton design pattern {problem}"),
        place::class(context, &shape.own),
        2,
        vec![binary],
    );
}

fn report_cloneable(context: &Context, shape: &Shape, first: usize) {
    let index = context.resolver.index;
    let clone = shape.members.iter().copied().find(|member| is_clone(context, *member));
    let covariant = clone
        .and_then(|clone| clone.child_by_field_name("type"))
        .is_some_and(|written| !matches!(context.text(written), "Object" | "java.lang.Object"));
    if clone.is_some_and(|clone| !covariant && throws_unsupported(context, clone)) {
        return;
    }
    let direct = index
        .get(&shape.own)
        .is_some_and(|info| info.interfaces.iter().any(|name| name == "java.lang.Cloneable"));
    let cloneable = index.is_subtype_seen(&shape.own, "java.lang.Cloneable");
    let binary = names::binary(context, &shape.own);
    let class = format!("Class ({binary}) using singleton design pattern");
    let on_clone = |pattern: &'static str, clone: Node, problem: &str| {
        let line = if covariant {
            Some(first)
        } else {
            lines::method_start(context, clone)
        };
        if let Some(line) = line {
            report_method(context, shape, (pattern, clone, line), &format!("{class} {problem}"));
        }
    };
    let directly = "directly implements Cloneable interface.";
    match clone {
        Some(clone) if direct => on_clone("SING_SINGLETON_IMPLEMENTS_CLONEABLE", clone, directly),
        None if direct => report_class(context, shape, ("SING_SINGLETON_IMPLEMENTS_CLONEABLE", first), directly),
        _ if cloneable => report_class(
            context,
            shape,
            ("SING_SINGLETON_INDIRECTLY_IMPLEMENTS_CLONEABLE", first),
            "indirectly implements Cloneable interface.",
        ),
        _ => {}
    }
    if let Some(clone) = clone.filter(|_| !cloneable) {
        on_clone(
            "SING_SINGLETON_IMPLEMENTS_CLONE_METHOD",
            clone,
            "implements clone() method without being an unconditional CloneNotSupportedException-thrower.",
        );
    }
}

/// Reports something on a method of the class.
fn report_method(
    context: &Context,
    shape: &Shape,
    (pattern, method, line): (&'static str, Node, usize),
    message: &str,
) {
    let label = names::method(context, &shape.own, method, None);
    context.report_listed(
        pattern,
        method,
        line,
        message.to_string(),
        place::function(&label),
        2,
        vec![names::binary(context, &shape.own)],
    );
}

/// Reports the getter of the instance made last when it is not synchronized and one of the getters is lazy.
fn report_getter(context: &Context, shape: &Shape, getters: &[Getter], created: &[String]) {
    let latest = |getter: &&Getter| created.iter().rposition(|field| *field == getter.field);
    let eager = getters.iter().filter(|getter| getter.eager).max_by_key(latest);
    let Some(kept) = eager.or(getters.last()).map(|getter| &getter.field) else {
        return;
    };
    let chosen = getters.iter().rev().find(|getter| getter.field == *kept);
    if let Some(getter) =
        chosen.filter(|getter| !synchronized(context, getter.declaration) && getters.iter().any(|other| other.lazy))
        && let Some(line) = lines::method_start(context, getter.declaration)
    {
        let binary = names::binary(context, &shape.own);
        let message =
            format!("Instance-getter method of class using singleton design pattern ({binary}) is not synchronized.");
        let at = ("SING_SINGLETON_GETTER_NOT_SYNCHRONIZED", getter.declaration, line);
        report_method(context, shape, at, &message);
    }
}

fn synchronized(context: &Context, method: Node) -> bool {
    if has_modifier(method, "synchronized")
        || (context.resolver.index.lombok && super::super::lombok::annotated(context, method, "Synchronized"))
    {
        return true;
    }
    let mut code = Vec::new();
    own_code(method, &mut code);
    code.iter().any(|node| node.kind() == "synchronized_statement")
}

pub fn is_clone(context: &Context, member: Node) -> bool {
    member.kind() == "method_declaration"
        && member
            .child_by_field_name("name")
            .is_some_and(|name| context.text(name) == "clone")
        && member.child_by_field_name("parameters").is_some_and(|parameters| {
            named_children(parameters)
                .iter()
                .all(|part| part.kind().ends_with("comment"))
        })
}

/// Whether a method cannot end but by throwing a `CloneNotSupportedException` it creates: no `return`, and a last
/// statement that throws a new one, written in place or kept in a local first.
pub fn throws_unsupported(context: &Context, method: Node) -> bool {
    let Some(body) = method.child_by_field_name("body") else {
        return false;
    };
    let code = Method::of(context, method);
    if code.code.iter().any(|node| node.kind() == "return_statement") {
        return false;
    }
    let last = named_children(body)
        .into_iter()
        .rfind(|part| !part.kind().ends_with("comment"));
    let Some(thrown) = last
        .filter(|last| last.kind() == "throw_statement")
        .and_then(|last| last.named_child(0))
    else {
        return false;
    };
    let mut thrown = crate::java::types::expr::unwrap(thrown);
    if thrown.kind() == "identifier"
        && let Some(value) = code.single.get(context.text(thrown))
    {
        thrown = crate::java::types::expr::unwrap(*value);
    }
    thrown.kind() == "object_creation_expression"
        && !children(thrown).iter().any(|part| part.kind() == "class_body")
        && thrown
            .child_by_field_name("type")
            .and_then(|written| context.resolver.type_node(written))
            .is_some_and(|kind| kind.erased().name() == "java.lang.CloneNotSupportedException")
}
