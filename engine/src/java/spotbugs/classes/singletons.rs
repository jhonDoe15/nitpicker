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
            None => return Reporter { context, shape }.report_rest(getters, created),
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
                return Reporter { context, shape }.report_rest(getters, created);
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
    Reporter { context, shape }.report_rest(getters, created);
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

struct Reporter<'c, 'a, 's> {
    context: &'c Context<'a>,
    shape: &'c Shape<'s>,
}

impl Reporter<'_, '_, '_> {
    fn report_rest(&self, getters: &[Getter], created: &[String]) {
        if let Some(first) = self.shape.first_line {
            if self.is_a("java.io.Serializable") {
                self.report_class(
                    "SING_SINGLETON_IMPLEMENTS_SERIALIZABLE",
                    first,
                    "directly or indirectly implements Serializable interface.",
                );
            }
            self.report_cloneable(first);
        }
        self.report_getter(getters, created);
    }

    fn is_a(&self, class: &str) -> bool {
        self.context.resolver.index.is_subtype_seen(&self.shape.own, class)
    }

    fn report_cloneable(&self, first: usize) {
        let clone = self
            .shape
            .members
            .iter()
            .copied()
            .find(|member| is_clone(self.context, *member));
        let is_covariant = clone
            .and_then(|clone| clone.child_by_field_name("type"))
            .is_some_and(|written| !matches!(self.context.text(written), "Object" | "java.lang.Object"));
        if clone.is_some_and(|clone| !is_covariant && throws_unsupported(self.context, clone)) {
            return;
        }
        let clone = clone.map(|clone| {
            let line = lines::method_start(self.context, clone);
            (clone, if is_covariant { Some(first) } else { line })
        });
        if self.is_a("java.lang.Cloneable") {
            return self.report_interface(first, clone);
        }
        if let Some((clone, Some(line))) = clone {
            self.report_method(
                "SING_SINGLETON_IMPLEMENTS_CLONE_METHOD",
                (clone, line),
                "implements clone() method without being an unconditional CloneNotSupportedException-thrower.",
            );
        }
    }

    /// Reports a class that is `Cloneable`: directly on its `clone()` with the line, when it has one.
    fn report_interface(&self, first: usize, clone: Option<(Node, Option<usize>)>) {
        let index = self.context.resolver.index;
        let is_direct = index
            .get(&self.shape.own)
            .is_some_and(|info| info.interfaces.iter().any(|name| name == "java.lang.Cloneable"));
        let (pattern, problem) = if is_direct {
            (
                "SING_SINGLETON_IMPLEMENTS_CLONEABLE",
                "directly implements Cloneable interface.",
            )
        } else {
            (
                "SING_SINGLETON_INDIRECTLY_IMPLEMENTS_CLONEABLE",
                "indirectly implements Cloneable interface.",
            )
        };
        match clone.filter(|_| is_direct) {
            Some((clone, Some(line))) => self.report_method(pattern, (clone, line), problem),
            Some((_, None)) => {}
            None => self.report_class(pattern, first, problem),
        }
    }

    /// Reports the getter of the instance made last when it is not synchronized and one of the getters is lazy.
    fn report_getter(&self, getters: &[Getter], created: &[String]) {
        let latest = |getter: &&Getter| created.iter().rposition(|field| *field == getter.field);
        let eager = getters.iter().filter(|getter| getter.eager).max_by_key(latest);
        let Some(kept) = eager.or(getters.last()).map(|getter| &getter.field) else {
            return;
        };
        let has_lazy = getters.iter().any(|other| other.lazy);
        let chosen = getters.iter().rev().find(|getter| getter.field == *kept);
        if let Some(getter) = chosen.filter(|getter| has_lazy && !synchronized(self.context, getter.declaration))
            && let Some(line) = lines::method_start(self.context, getter.declaration)
        {
            let binary = names::binary(self.context, &self.shape.own);
            let message = format!(
                "Instance-getter method of class using singleton design pattern ({binary}) is not synchronized."
            );
            let pattern = "SING_SINGLETON_GETTER_NOT_SYNCHRONIZED";
            self.report_on(pattern, (getter.declaration, line), message);
        }
    }

    /// Reports something on the line of the class.
    fn report_class(&self, pattern: &'static str, line: usize, problem: &str) {
        let (context, shape) = (self.context, self.shape);
        let binary = names::binary(context, &shape.own);
        let message = format!("Class ({binary}) using singleton design pattern {problem}");
        let place = place::class(context, &shape.own);
        context.report_listed(pattern, shape.class, line, message, place, 2, vec![binary]);
    }

    /// Reports something about the class on one of its methods.
    fn report_method(&self, pattern: &'static str, at: (Node, usize), problem: &str) {
        let binary = names::binary(self.context, &self.shape.own);
        let message = format!("Class ({binary}) using singleton design pattern {problem}");
        self.report_on(pattern, at, message);
    }

    fn report_on(&self, pattern: &'static str, (method, line): (Node, usize), message: String) {
        let (context, own) = (self.context, &self.shape.own);
        let place = place::function(&names::method(context, own, method, None));
        context.report_listed(
            pattern,
            method,
            line,
            message,
            place,
            2,
            vec![names::binary(context, own)],
        );
    }
}
