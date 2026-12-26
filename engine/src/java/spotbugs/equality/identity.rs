//! When an inherited `equals(Object)` is identity by design, so fields a subclass adds stay out of it on purpose
//! (#4044): `equality::equals` asks this before it reports EQ_DOESNT_OVERRIDE_EQUALS outside `--spotbugs-exact`.
//! Only the source of the class that declares `equals` is evidence, read closed: every field the body reads must
//! be one of the declaring class's own (directly, or through a getter of the class that only returns it), and
//! every other call must resolve to a JDK comparison: `equals(Object)` on a value other than `this` or `super`,
//! `Object.getClass`, `Class.isAssignableFrom`, `Objects.equals` or `deepEquals`, `Arrays.equals` or
//! `deepEquals`, or a boxed type's static `compare`. A project method of one of those names, anything else, or a
//! class read only from a class file keeps the finding. Two shapes then count. A persistent class (`@Entity`,
//! `@MappedSuperclass`, `@Embeddable`) inheriting an `equals` that a mapped class declares and that compares only
//! `@Id` or `@EmbeddedId` fields: entity identity is the primary key. And an `equals` that tests `getClass()` of
//! the receiver against the argument's and leaves out of its own instance fields (not `transient`) at least one that
//! holds state of its own, beside a key the class keeps apart from it: it is defined by a key. The key is closed
//! only when every compared field is private or final, of a primitive, boxed or `String` type, initialised by
//! nothing or a literal, and written only with `=` from a literal or from a parameter its method uses nowhere else.
//! A left-out field then holds state when it is private or final and written the same way; one written in
//! `hashCode()` or `toString()` is a cache, which does not count. Any other write, to a compared field or to a
//! left-out one, keeps the finding, as does a left-out field the class never writes. Neither shape applies when the
//! reported class, or one between it and the declaring class, declares a `hashCode()` of its own.
use super::super::Context;
use super::equals::takes;
use crate::engine::source::{named_children, walk};
use crate::java::helpers::{declarators, has_modifier};
use crate::java::types::expr::unwrap;
use crate::java::types::model::{ClassInfo, OBJECT, Type, flag};
use std::collections::{HashMap, HashSet};
use tree_sitter::Node;

const PERSISTENCE: [&str; 2] = ["javax.persistence.", "jakarta.persistence."];
const PERSISTENT: &[&str] = &["Entity", "MappedSuperclass", "Embeddable"];
const MAPPED: &[&str] = &["Entity", "MappedSuperclass"];
const KEYS: &[&str] = &["Id", "EmbeddedId"];
/// The JDK methods an `equals` calls to compare what it read, which read no state of the class: declaring class
/// and name, as the call resolves.
const COMPARING: &[(&str, &str)] = &[
    ("java.lang.Object", "getClass"),
    ("java.lang.Class", "isAssignableFrom"),
    ("java.util.Objects", "equals"),
    ("java.util.Objects", "deepEquals"),
    ("java.util.Arrays", "equals"),
    ("java.util.Arrays", "deepEquals"),
    ("java.lang.Boolean", "compare"),
    ("java.lang.Byte", "compare"),
    ("java.lang.Character", "compare"),
    ("java.lang.Short", "compare"),
    ("java.lang.Integer", "compare"),
    ("java.lang.Long", "compare"),
    ("java.lang.Float", "compare"),
    ("java.lang.Double", "compare"),
];

fn persistence(names: &[String], kinds: &[&str]) -> bool {
    let kind = |name: &String| {
        PERSISTENCE
            .iter()
            .filter_map(|prefix| name.strip_prefix(prefix))
            .any(|rest| kinds.contains(&rest))
    };
    names.iter().any(kind)
}

/// What the class's own writes to an instance field show it holds.
#[derive(Clone, Copy, PartialEq)]
enum Held {
    /// A value of its own: stored from a parameter used for nothing else, beside a closed key.
    State,
    /// A cache: written inside `hashCode()` or `toString()`.
    Cache,
    /// Nothing the class's code shows: never written in it, or written from something else.
    Unknown,
}

/// What an `equals` body reads, when every part of it is accounted for.
struct Reading {
    /// The declaring class's own fields it compares.
    compared: HashSet<String>,
    /// It tests `getClass()` against the argument's.
    exact: bool,
    /// The declaring class's own instance fields that are not `transient`, with what each holds.
    fields: HashMap<String, Held>,
}

/// Whether the `equals` that `declaring` passes down to `own` is identity by design.
pub fn by_design(context: &Context, own: &str, declaring: &ClassInfo) -> bool {
    let index = context.resolver.index;
    // A class below the declaring one with a `hashCode()` of its own hashes what the inherited `equals` leaves out.
    for name in index
        .superclasses(own)
        .into_iter()
        .take_while(|name| *name != declaring.name)
    {
        let Some(info) = index.get(&name) else { return false };
        if info
            .methods
            .iter()
            .any(|method| method.name == "hashCode" && method.parameters.is_empty())
        {
            return false;
        }
    }
    let Some(reading) = read(context, declaring) else {
        return false;
    };
    let keys = |field: &String| {
        index
            .field(&declaring.name, field)
            .is_some_and(|(_, field)| persistence(&field.annotations, KEYS))
    };
    let persistent = index
        .get(own)
        .is_some_and(|info| persistence(&info.class_annotations, PERSISTENT))
        && persistence(&declaring.class_annotations, MAPPED)
        && reading.compared.iter().all(keys);
    let omitted: Vec<Held> = reading
        .fields
        .iter()
        .filter(|(field, _)| !reading.compared.contains(*field))
        .map(|(_, held)| *held)
        .collect();
    let own = reading.compared.iter().all(|field| reading.fields.contains_key(field));
    let keyed = reading.exact && own && omitted.contains(&Held::State) && !omitted.contains(&Held::Unknown);
    !reading.compared.is_empty() && (persistent || keyed)
}

fn read(context: &Context, declaring: &ClassInfo) -> Option<Reading> {
    if let Some(class) = context.classes.get(&declaring.name) {
        return read_in(context, *class, &declaring.name);
    }
    let within = |other: &Context| read_in(other, *other.classes.get(&declaring.name)?, &declaring.name);
    context
        .elsewhere
        .within(context.project, &declaring.name, within)
        .flatten()
}

fn read_in<'a>(context: &Context<'a>, class: Node<'a>, name: &str) -> Option<Reading> {
    let members = class.child_by_field_name("body").map_or_default(named_children);
    let instance = members
        .iter()
        .filter(|member| member.kind() == "field_declaration" && !has_modifier(**member, "static"));
    let names: Vec<String> = instance
        .filter(|member| !has_modifier(**member, "transient"))
        .flat_map(|member| declarators(*member))
        .filter_map(|declarator| {
            declarator
                .child_by_field_name("name")
                .map(|written| context.text(written).to_string())
        })
        .collect();
    let equals = members.iter().find(|member| {
        let parameters = member.child_by_field_name("parameters");
        let named = member
            .child_by_field_name("name")
            .is_some_and(|written| context.text(written) == "equals");
        member.kind() == "method_declaration" && named && takes(&context.resolver.parameters(parameters).0, OBJECT)
    });
    let equals = equals?;
    let body = equals.child_by_field_name("body")?;
    let argument = argument_names(context, *equals, body);
    let mut reading = Reading {
        compared: HashSet::new(),
        exact: false,
        fields: HashMap::new(),
    };
    let mut closed = true;
    walk(body, |node| {
        reading.exact |= compares_classes(context, &argument, node);
        match node.kind() {
            "method_invocation" => match getter(context, class, node) {
                Some(field) => {
                    reading.compared.insert(field);
                }
                None => closed &= comparing(context, node),
            },
            "identifier" | "field_access" => {
                let Some((holder, field)) = super::super::fields::field_key(context, node) else {
                    return;
                };
                let constant = context
                    .resolver
                    .index
                    .field(&holder, &field)
                    .is_some_and(|(_, found)| found.flags & flag::STATIC != 0);
                if holder == name {
                    reading.compared.extend((!constant).then_some(field));
                } else {
                    closed &= constant;
                }
            }
            _ => {}
        }
    });
    reading.fields = held(context, class, &members, name, &names, &reading.compared);
    closed.then_some(reading)
}

/// A call `equals` makes only to compare: one of `COMPARING`, or `equals(Object)` on a value other than `this` or
/// `super`, as the call resolves.
fn comparing(context: &Context, call: Node) -> bool {
    let Some(resolved) = context.resolver.resolve_call(call) else {
        return false;
    };
    let value = call
        .child_by_field_name("object")
        .is_some_and(|object| !matches!(object.kind(), "this" | "super"));
    let equals = value && resolved.method.name == "equals" && takes(&resolved.method.parameters, OBJECT);
    equals || COMPARING.contains(&(resolved.declaring.as_str(), resolved.method.name.as_str()))
}

/// The types whose value no code can change in place, so a compared field of one changes only by a write.
const VALUES: &[&str] = &[
    "java.lang.String",
    "java.lang.Boolean",
    "java.lang.Byte",
    "java.lang.Character",
    "java.lang.Short",
    "java.lang.Integer",
    "java.lang.Long",
    "java.lang.Float",
    "java.lang.Double",
];

/// What each of `names`, instance fields of the class `name`, holds, read closed from every write in the class body.
/// A left-out field holds state only while the compared fields are a key apart from it: each compared field is
/// private or final, of a primitive, boxed or `String` type, initialised by nothing or a literal, and written only
/// with `=` from a literal or from a parameter that its method uses nowhere else. Any other write to a compared
/// field (compound, `++`, an expression, a call, a field, inside a lambda or a nested class) makes
/// every left-out field unknown. A left-out field then holds state when it is private or final and the class
/// writes it with `=` from a parameter its method uses nowhere else; a write in `hashCode()` or `toString()` is a
/// cache; any other write leaves it unknown.
fn held<'a>(
    context: &Context<'a>,
    class: Node<'a>,
    members: &[Node<'a>],
    name: &str,
    names: &[String],
    compared: &HashSet<String>,
) -> HashMap<String, Held> {
    let Some(body) = class.child_by_field_name("body") else {
        return HashMap::new();
    };
    let fields = Fields { context, name, body };
    let mut closed = compared
        .iter()
        .all(|field| fields.is_sealed(field) && fields.holds_value(field))
        && members
            .iter()
            .filter(|member| member.kind() == "field_declaration")
            .flat_map(|member| declarators(*member))
            .all(|declarator| fields.is_simple(declarator, compared));
    let mut writes: HashMap<String, Vec<Held>> = names.iter().map(|field| (field.clone(), Vec::new())).collect();
    walk(body, |node| {
        let Some(write) = fields.write(node) else { return };
        if compared.contains(&write.field) {
            closed &= write.stores_parameter || write.written.is_some_and(literal);
        } else if let Some(kinds) = writes.get_mut(&write.field) {
            kinds.push(if write.member.is_some_and(|member| computes_only(context, member)) {
                Held::Cache
            } else if write.stores_parameter && fields.is_sealed(&write.field) {
                Held::State
            } else {
                Held::Unknown
            });
        }
    });
    writes
        .into_iter()
        .map(|(field, kinds)| {
            let held = if kinds.contains(&Held::Cache) {
                Held::Cache
            } else if closed && kinds.contains(&Held::State) {
                Held::State
            } else {
                Held::Unknown
            };
            (field, held)
        })
        .collect()
}

/// Whether a member is `hashCode()` or `toString()`.
fn computes_only(context: &Context, member: Node) -> bool {
    member.kind() == "method_declaration"
        && member
            .child_by_field_name("name")
            .is_some_and(|name| matches!(context.text(name), "hashCode" | "toString"))
        && member
            .child_by_field_name("parameters")
            .is_some_and(|list| list.named_child_count() == 0)
}

/// A write of a field of the class.
struct Write<'a> {
    field: String,
    /// The member that makes it.
    member: Option<Node<'a>>,
    /// The value a plain `=` stores outside lambdas and nested classes.
    written: Option<Node<'a>>,
    stores_parameter: bool,
}

/// The fields of one class.
struct Fields<'c, 'a> {
    context: &'c Context<'a>,
    name: &'c str,
    body: Node<'a>,
}

impl<'a> Fields<'_, 'a> {
    fn declared(&self, field: &str) -> Option<&crate::java::types::model::Field> {
        let (owner, found) = self.context.resolver.index.field(self.name, field)?;
        (owner.name == self.name).then_some(found)
    }

    fn is_sealed(&self, field: &str) -> bool {
        self.declared(field)
            .is_some_and(|found| found.is_private || found.flags & flag::FINAL != 0)
    }

    fn holds_value(&self, field: &str) -> bool {
        self.declared(field).is_some_and(|found| match &found.kind {
            Type::Primitive(_) => true,
            Type::Class(kind, _) => VALUES.contains(&kind.as_str()),
            _ => false,
        })
    }

    /// Whether a declared field starts with a literal, if it is compared and starts with a value at all.
    fn is_simple(&self, declarator: Node, compared: &HashSet<String>) -> bool {
        let field = declarator
            .child_by_field_name("name")
            .map_or_default(|name| self.context.text(name));
        declarator
            .child_by_field_name("value")
            .is_none_or(|initial| !compared.contains(field) || literal(unwrap(initial)))
    }

    fn write(&self, node: Node<'a>) -> Option<Write<'a>> {
        let (target, written) = match node.kind() {
            "assignment_expression" => {
                let plain = node
                    .child_by_field_name("operator")
                    .is_some_and(|operator| operator.kind() == "=");
                (
                    node.child_by_field_name("left")?,
                    node.child_by_field_name("right").filter(|_| plain).map(unwrap),
                )
            }
            "update_expression" => (named_children(node).into_iter().next()?, None),
            _ => return None,
        };
        let (_, field) =
            super::super::fields::field_key(self.context, unwrap(target)).filter(|(holder, _)| holder == self.name)?;
        let (member, nested) = enclosing(self.body, node);
        let written = written.filter(|_| !nested);
        let stores_parameter = written
            .zip(member)
            .is_some_and(|(written, member)| sole_parameter(self.context, member, written));
        Some(Write {
            field,
            member,
            written,
            stores_parameter,
        })
    }
}

fn literal(node: Node) -> bool {
    node.kind().ends_with("_literal") || matches!(node.kind(), "true" | "false")
}

/// The member of the class body that holds `node`, and whether a lambda or a nested class body lies between them.
fn enclosing<'a>(body: Node<'a>, node: Node<'a>) -> (Option<Node<'a>>, bool) {
    let mut nested = false;
    let mut current = node;
    while let Some(parent) = current.parent() {
        if parent.id() == body.id() {
            return (Some(current), nested);
        }
        nested |= matches!(
            current.kind(),
            "lambda_expression" | "class_body" | "enum_body" | "interface_body"
        );
        current = parent;
    }
    (None, nested)
}

/// Whether `value` is a bare parameter of `member` (a method or constructor) that appears nowhere else in its body.
fn sole_parameter(context: &Context, member: Node, value: Node) -> bool {
    let named =
        value.kind() == "identifier" && matches!(member.kind(), "method_declaration" | "constructor_declaration");
    let list = member.child_by_field_name("parameters").map_or_default(named_children);
    let parameter = named
        && list
            .iter()
            .filter_map(|parameter| parameter.child_by_field_name("name"))
            .any(|name| context.text(name) == context.text(value));
    let Some(body) = member.child_by_field_name("body").filter(|_| parameter) else {
        return false;
    };
    let mut uses = 0;
    walk(body, |node| {
        let member_name = node.parent().is_some_and(|parent| {
            let field = parent.kind() == "field_access"
                && parent
                    .child_by_field_name("field")
                    .is_some_and(|field| field.id() == node.id());
            let method = parent.kind() == "method_invocation"
                && parent
                    .child_by_field_name("name")
                    .is_some_and(|name| name.id() == node.id());
            field || method
        });
        uses += usize::from(node.kind() == "identifier" && !member_name && context.text(node) == context.text(value));
    });
    uses == 1
}

/// The field a call without arguments to a method of `class` reads, when its whole body is `return field;`.
fn getter(context: &Context, class: Node, call: Node) -> Option<String> {
    let none = call
        .child_by_field_name("arguments")
        .is_some_and(|list| list.named_child_count() == 0);
    let resolved = context.resolver.resolve_call(call).filter(|_| none)?;
    let owner = context
        .classes
        .get(&resolved.declaring)
        .filter(|owner| owner.id() == class.id())?;
    let members = owner.child_by_field_name("body").map_or_default(named_children);
    let method = members.into_iter().find(|member| {
        let named = member
            .child_by_field_name("name")
            .is_some_and(|name| context.text(name) == resolved.method.name);
        let bare = member
            .child_by_field_name("parameters")
            .is_some_and(|list| list.named_child_count() == 0);
        member.kind() == "method_declaration" && named && bare
    })?;
    let statements = method.child_by_field_name("body").map_or_default(named_children);
    let [statement] = statements[..] else { return None };
    let value = named_children(statement)
        .into_iter()
        .next()
        .filter(|_| statement.kind() == "return_statement")?;
    let (holder, field) = super::super::fields::field_key(context, unwrap(value))?;
    (resolved.declaring == holder).then_some(field)
}

/// Which object a `getClass()` call asks: the receiver of `equals` (`this` or bare), or its argument (the
/// parameter, a local cast from it, or a cast of it).
#[derive(PartialEq)]
enum Side {
    Receiver,
    Argument,
}

fn class_call(context: &Context, argument: &HashSet<String>, node: Option<Node>) -> Option<Side> {
    let node = node.map(unwrap).filter(|node| node.kind() == "method_invocation")?;
    let named = node
        .child_by_field_name("name")
        .is_some_and(|name| context.text(name) == "getClass");
    let bare = node
        .child_by_field_name("arguments")
        .is_some_and(|list| list.named_child_count() == 0);
    if !(named && bare) {
        return None;
    }
    let Some(object) = node.child_by_field_name("object").map(unwrap) else {
        return Some(Side::Receiver);
    };
    let object = if object.kind() == "cast_expression" {
        object.child_by_field_name("value").map(unwrap)?
    } else {
        object
    };
    match object.kind() {
        "this" => Some(Side::Receiver),
        "identifier" if argument.contains(context.text(object)) => Some(Side::Argument),
        _ => None,
    }
}

/// `getClass() != o.getClass()`, `==` or `getClass().equals(o.getClass())`, one side on the receiver and the other
/// on the argument: only objects of one class are equal.
fn compares_classes(context: &Context, argument: &HashSet<String>, node: Node) -> bool {
    let (left, right) = match node.kind() {
        "binary_expression"
            if matches!(
                node.child_by_field_name("operator").map(|operator| operator.kind()),
                Some("==" | "!=")
            ) =>
        {
            (node.child_by_field_name("left"), node.child_by_field_name("right"))
        }
        "method_invocation"
            if node
                .child_by_field_name("name")
                .is_some_and(|name| context.text(name) == "equals") =>
        {
            (
                node.child_by_field_name("object"),
                node.child_by_field_name("arguments")
                    .and_then(|list| list.named_child(0)),
            )
        }
        _ => return false,
    };
    let sides = [
        class_call(context, argument, left),
        class_call(context, argument, right),
    ];
    sides.contains(&Some(Side::Receiver)) && sides.contains(&Some(Side::Argument))
}

/// The names that stand for the argument of `equals`: its parameter and every local initialized with a cast of it.
fn argument_names(context: &Context, equals: Node, body: Node) -> HashSet<String> {
    let list = equals.child_by_field_name("parameters").map_or_default(named_children);
    let mut names: HashSet<String> = list
        .iter()
        .filter_map(|parameter| parameter.child_by_field_name("name"))
        .map(|name| context.text(name).to_string())
        .collect();
    let parameter = names.clone();
    walk(body, |node| {
        let Some(value) = node
            .child_by_field_name("value")
            .map(unwrap)
            .filter(|_| node.kind() == "variable_declarator")
        else {
            return;
        };
        let cast = value.kind() == "cast_expression"
            && value
                .child_by_field_name("value")
                .map(unwrap)
                .is_some_and(|inner| inner.kind() == "identifier" && parameter.contains(context.text(inner)));
        if cast {
            names.extend(
                node.child_by_field_name("name")
                    .map(|name| context.text(name).to_string()),
            );
        }
    });
    names
}
