//! SpotBugs' FindDeadLocalStores rebuilt on the engine's flow graph from the documented meaning of its patterns
//! and from what SpotBugs 4.9.8 reports on test code: DLS_DEAD_LOCAL_STORE, DLS_DEAD_LOCAL_STORE_SHADOWS_FIELD,
//! DLS_DEAD_LOCAL_STORE_OF_NULL, DLS_DEAD_STORE_OF_CLASS_LITERAL, DLS_DEAD_LOCAL_INCREMENT_IN_RETURN and
//! IP_PARAMETER_IS_DEAD_BUT_OVERWRITTEN.
//!
//! What the experiments show, and what this follows:
//! - A store is dead when no way from it reads the variable before the method ends or stores to it again. The ways
//!   include those into exception handlers: from a call to the handlers of unchecked exceptions and of what it
//!   declares, from an instruction that throws by itself (a division of whole numbers, an array access, a cast,
//!   `new`, a field of another object) to the handlers of runtime exceptions. What a lambda or a class inside the
//!   method reads counts as read where it is made; their own bodies are not looked at. Where the method can never
//!   end, nothing is read or stored later.
//! - Not reported on the line where the handler of a `finally` or `synchronized` block starts, when code of
//!   another line follows it.
//! - Not reported: constants (but `long` and `double` ones other than 0 and 1 when the slot takes other stores
//!   too), the exception of a handler and copies of it, and stores of `null` (but to a parameter whose value is
//!   never read). The names do not matter.
//! - The priority starts at medium, high for a parameter and for a variable named as an instance field of the
//!   method's own class (SHADOWS_FIELD), and always high for a parameter whose value is never read. A new object
//!   raises it one step; it drops one step for a read of an object's field, a copy of a variable holding a
//!   number other than `long` or `double` or a string, a store another store to the same slot can follow, a slot
//!   with four stores or more, and a dead `++` on a slot that has two or more.
//! - Variables and slots are those of javac: a variable takes the slot freed by one whose block has ended, and
//!   `for` over an array or collection, `switch` on strings or patterns, `try` with resources and `synchronized`
//!   take hidden slots.
//! - Findings of one method with the same pattern, name and priority make one, on the first line; for SHADOWS_FIELD
//!   the priorities merge too, on the line of the best. A variable the compiled code's table of names does not
//!   cover right after the store is named `$L` and its slot.
pub mod flow;
mod report;
pub(super) mod slots;
mod value;
mod walk;

use super::{Context, names};
use crate::engine::source::{children, named_children, parent};
use crate::java::flow::cfg::{self, Cfg, Exit};
use crate::java::helpers::{body_children, has_modifier};
use crate::java::types::model::flag;
use std::collections::HashSet;
use tree_sitter::Node;

fn parameters(list: Option<Node>) -> Vec<Node> {
    list.map_or_default(named_children)
        .into_iter()
        .filter(|part| matches!(part.kind(), "formal_parameter" | "spread_parameter"))
        .collect()
}

/// Whether a class gets the object around it as a hidden first parameter of its constructors.
fn inner(class: Node) -> bool {
    if class.kind() != "class_declaration" || has_modifier(class, "static") {
        return false;
    }
    let Some(holder) = parent(class) else { return false };
    match holder.kind() {
        "class_body" => parent(holder).is_some_and(|outer| {
            matches!(
                outer.kind(),
                "class_declaration"
                    | "enum_declaration"
                    | "record_declaration"
                    | "object_creation_expression"
                    | "enum_constant"
            )
        }),
        "block" | "constructor_body" => {
            let method = crate::engine::source::ancestor(
                class,
                &[
                    "method_declaration",
                    "constructor_declaration",
                    "static_initializer",
                    "lambda_expression",
                ],
            );
            method.is_some_and(|method| method.kind() != "static_initializer" && !has_modifier(method, "static"))
        }
        _ => false,
    }
}

pub fn dead_stores<'a>(context: &Context<'a>, class: Node<'a>) {
    if !context.wants(report::PATTERNS) {
        return;
    }
    let Some(own) = context.resolver.scope.names.get(&class.id()) else {
        return;
    };
    let info = context.resolver.index.get(own);
    let named = |is_static: bool| -> HashSet<String> {
        let fields = info.into_iter().flat_map(|info| &info.fields);
        let wanted = fields.filter(|field| (field.flags & flag::STATIC != 0) == is_static);
        wanted.map(|field| field.name.clone()).collect()
    };
    let (fields, statics) = (named(false), named(true));
    for (bodies, unit) in units(context, class, own) {
        let layout = slots::layout(context, &bodies, &unit.listed, unit.fixed, unit.hidden, unit.locked);
        let cfg = chained(context, &bodies);
        let last = *bodies.last().unwrap_or(&class);
        let holder = parent(last).map_or("", |holder| holder.kind());
        let is_initializer = matches!(holder, "static_initializer" | "class_body" | "enum_body_declarations");
        report::report(&report::Method {
            context,
            layout: &layout,
            live: &flow::run(context, &layout, &cfg),
            label: &unit.label,
            body: if is_initializer || unit.locked { class } else { last },
            fields: if unit.fixed { &statics } else { &fields },
            compact: unit.compact,
            handlers: &flow::handler_lines(context, &bodies),
        });
    }
}

/// The methods the compiled class has, each with the bodies it runs: a constructor also runs the initializer blocks.
fn units<'a>(context: &Context<'a>, class: Node<'a>, own: &str) -> Vec<(Vec<Node<'a>>, Unit<'a>)> {
    let members = body_children(class);
    let mut units = Vec::new();
    for member in &members {
        let unit = method(context, (class, own), *member);
        let body = member.child_by_field_name("body");
        units.extend(body.zip(unit).map(|(body, unit)| (vec![body], unit)));
    }
    let init_blocks: Vec<Node> = members
        .iter()
        .filter(|member| member.kind() == "block")
        .copied()
        .collect();
    let is_constructor = |member: &Node| {
        matches!(
            member.kind(),
            "constructor_declaration" | "compact_constructor_declaration"
        )
    };
    let has_constructor = members.iter().any(is_constructor);
    if has_constructor {
        for (bodies, _) in units.iter_mut().filter(|(_, unit)| unit.runs_init) {
            bodies.splice(0..0, init_blocks.iter().copied());
        }
    } else if !init_blocks.is_empty() {
        units.push((init_blocks, default_constructor(context, class, own)));
    }
    let static_blocks = members.iter().filter(|member| member.kind() == "static_initializer");
    let static_blocks =
        static_blocks.filter_map(|member| children(*member).into_iter().find(|part| part.kind() == "block"));
    let static_blocks: Vec<Node> = static_blocks.collect();
    if !static_blocks.is_empty() {
        let owner = names::binary(context, own);
        let simple = owner.rsplit(['.', '$']).next().unwrap_or_default();
        let unit = Unit {
            fixed: true,
            ..Unit::of(format!("{owner}.<static initializer for {simple}>()"))
        };
        units.push((static_blocks, unit));
    }
    units
}

fn method<'a>(context: &Context<'a>, (class, own): (Node<'a>, &str), member: Node<'a>) -> Option<Unit<'a>> {
    let listed = |of: Node<'a>| parameters(of.child_by_field_name("parameters"));
    let unit = match member.kind() {
        "method_declaration" => Unit {
            listed: listed(member),
            fixed: has_modifier(member, "static"),
            locked: super::lombok::annotated(context, member, "Synchronized"),
            ..Unit::of(names::method(context, own, member, None))
        },
        "constructor_declaration" => {
            let is_enum = class.kind() == "enum_declaration";
            let body = member.child_by_field_name("body");
            Unit {
                listed: listed(member),
                hidden: if is_enum { 2 } else { u16::from(inner(class)) },
                runs_init: body.is_some_and(|body| !delegates(body)),
                ..Unit::of(names::method(context, own, member, outer(context, class).as_deref()))
            }
        }
        "compact_constructor_declaration" => Unit {
            listed: listed(class),
            compact: true,
            runs_init: true,
            ..Unit::of(names::method(context, own, class, None))
        },
        _ => return None,
    };
    Some(unit)
}

/// The class around an inner class, whose instance its constructor is given.
fn outer(context: &Context, class: Node) -> Option<String> {
    let nest = crate::java::types::scope::enclosing_types(context.resolver.scope, class);
    nest.get(1).filter(|_| inner(class)).cloned()
}

/// The constructor the compiler writes for a class without one.
fn default_constructor<'a>(context: &Context<'a>, class: Node<'a>, own: &str) -> Unit<'a> {
    let is_anonymous = class.kind() == "object_creation_expression";
    let hidden = match class.kind() {
        "enum_declaration" => 2,
        "object_creation_expression" => {
            let given = context.compiled().anonymous_constructor(context.resolver, class);
            given
                .iter()
                .map(|ty| if slots::wide(ty.as_ref()) { 2 } else { 1 })
                .sum()
        }
        _ => u16::from(inner(class)),
    };
    let label = if is_anonymous {
        names::anonymous(context, own, class)
    } else {
        names::method(context, own, class, outer(context, class).as_deref())
    };
    Unit {
        hidden,
        ..Unit::of(label)
    }
}

fn delegates(body: Node) -> bool {
    let first = named_children(body)
        .into_iter()
        .find(|part| !part.kind().ends_with("comment"));
    first.is_some_and(|first| {
        first.kind() == "explicit_constructor_invocation"
            && first
                .child_by_field_name("constructor")
                .is_some_and(|called| called.kind() == "this")
    })
}

/// A method as the compiled code has it: what javac and Lombok put before the written parameters and the body.
struct Unit<'a> {
    listed: Vec<Node<'a>>,
    label: String,
    fixed: bool,
    /// Slots before the written parameters.
    hidden: u16,
    /// A compact constructor.
    compact: bool,
    /// Lombok's `@Synchronized`: the body runs in a `synchronized` block, with the lock in a slot of its own.
    locked: bool,
    /// A constructor that runs the class's instance initializer blocks (does not delegate with `this(...)`).
    runs_init: bool,
}

impl<'a> Unit<'a> {
    /// An instance method without parameters.
    fn of(label: String) -> Self {
        Unit {
            listed: Vec::new(),
            label,
            fixed: false,
            hidden: 0,
            compact: false,
            locked: false,
            runs_init: false,
        }
    }
}

/// The flow graph of bodies run one after the other, as the static initializer blocks of a class are.
fn chained<'a>(context: &Context<'a>, bodies: &[Node<'a>]) -> Cfg<'a> {
    let mut all = cfg::build_with(context.file, bodies[0], &|_| Vec::new(), true);
    for body in &bodies[1..] {
        let next = cfg::build_with(context.file, *body, &|_| Vec::new(), true);
        let shift = all.blocks.len();
        let moved = |block: &mut usize| *block += shift;
        all.blocks[all.end].exit = Exit::Jump(shift);
        for mut block in next.blocks {
            match &mut block.exit {
                Exit::End => {}
                Exit::Jump(to) => moved(to),
                Exit::Branch(_, holds, fails) => {
                    moved(holds);
                    moved(fails);
                }
                Exit::Any(all) => all.iter_mut().for_each(moved),
            }
            block
                .catches
                .iter_mut()
                .flatten()
                .for_each(|catch| moved(&mut catch.block));
            all.blocks.push(block);
        }
        all.end = next.end + shift;
    }
    all
}
