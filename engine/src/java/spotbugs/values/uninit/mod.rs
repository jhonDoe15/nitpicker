//! UR_UNINIT_READ (FindUninitializedGet): a constructor reads a field of its class through `this` before anything
//! writes it. javac's order counts: the field initializers and initializer blocks run first in every constructor
//! that does not start with `this(...)`, a `finally` block comes before the `catch` blocks and again before each jump
//! out of it, and a write anywhere earlier counts, on any instance and on any path. Only the first read of each field
//! counts; it is not reported inside a loop javac jumps back in (see `loops`), nor at priority 2 when javac follows it
//! with `ifnonnull` (see `checks`), and `field++` or `field += x` is no read. Nothing counts after a call made on the
//! class itself or a `start` call (see `walk`), a `super.` call or a `new` of the class.
//! An anonymous class or enum constant body has the implicit constructor javac writes for it, named after its binary name,
//! and only its initializers to run, also when it captures variables or passes arguments to its super constructor.
//! A constructor with a parameter whose class name starts with the class's own is skipped.
//!
//! Priority 1 names the parameter the constructor probably meant: of the parameters of the field's erased type the
//! constructor never uses, the one closest to the field's name, else the only one of that type whose name is at most
//! two edits from the field's. Otherwise priority 2, placed on the field.
mod checks;
mod hidden;
pub(crate) mod loops;
mod reads;
mod walk;

use super::super::{Context, names, place, statements};
use crate::engine::source::{children, parent, walk as every};
use crate::java::helpers::{calls_this_first, edit_distance};
use crate::java::types::expr::Binding;
use crate::java::types::model::Type;
use tree_sitter::Node;

pub const PATTERN: &str = "UR_UNINIT_READ";

struct Parameter {
    name: String,
    kind: Type,
    used: bool,
}

/// Whether the constructor's code loads a parameter: any use but as the target of a plain assignment.
fn uses(context: &Context, body: Node, name: &str) -> bool {
    let mut found = false;
    every(body, |node| {
        if found || node.kind() != "identifier" || context.text(node) != name {
            return;
        }
        let assigned = parent(node).is_some_and(|holder| {
            holder.kind() == "assignment_expression"
                && holder
                    .child_by_field_name("left")
                    .is_some_and(|left| left.id() == node.id())
                && holder
                    .child_by_field_name("operator")
                    .is_some_and(|operator| context.text(operator) == "=")
        });
        found = !assigned && matches!(context.resolver.binding(node, name), Some(Binding::Local(_)));
    });
    found
}

/// The parameters javac gives a constructor: the instance around an inner class, the name and ordinal of an enum
/// constant, then the declared ones.
fn parameters(context: &Context, class: Node, constructor: Option<Node>) -> Vec<Parameter> {
    let mut found = Vec::new();
    if let Some(outer) = crate::java::javac::instance_around(context.resolver, class) {
        found.push(Parameter {
            name: "this$0".into(),
            kind: Type::class(&outer),
            used: true,
        });
    }
    if class.kind() == "enum_declaration" {
        found.push(Parameter {
            name: "$enum$name".into(),
            kind: Type::class("java.lang.String"),
            used: true,
        });
        found.push(Parameter {
            name: "$enum$ordinal".into(),
            kind: Type::Primitive("int"),
            used: true,
        });
    }
    let Some(constructor) = constructor else { return found };
    let list = constructor.child_by_field_name("parameters");
    let (erased, _, _) = context.resolver.parameters(list);
    let declared = list
        .map_or_default(children)
        .into_iter()
        .filter(|part| matches!(part.kind(), "formal_parameter" | "spread_parameter"));
    let body = constructor.child_by_field_name("body");
    for (parameter, kind) in declared.zip(erased) {
        let name = parameter.child_by_field_name("name").or_else(|| {
            crate::engine::source::named_children(parameter)
                .into_iter()
                .rev()
                .find(|part| part.kind() == "variable_declarator")
                .and_then(|part| part.child_by_field_name("name"))
        });
        let name = name.map_or_default(|name| context.text(name).to_string());
        let used = body.is_some_and(|body| uses(context, body, &name));
        found.push(Parameter { name, kind, used });
    }
    found
}

/// The parameters of the constructor javac writes for an anonymous class or an enum constant body: the hidden ones in
/// front, the arguments it passes to the super constructor under the names that constructor declares (so priority 1
/// can name one), then the variables it captures.
fn anonymous_parameters(context: &Context, creation: Node) -> Vec<Parameter> {
    let hidden = |name: &str, kind: Option<Type>| Parameter {
        name: name.into(),
        kind: kind.unwrap_or_else(|| Type::class("?")),
        used: true,
    };
    let types = context.compiled().anonymous_constructor(context.resolver, creation);
    let called = context.resolver.call_formals(creation);
    let passed = called.as_ref().map_or_else(
        || {
            creation.child_by_field_name("arguments").map_or(0, |list| {
                children(list)
                    .into_iter()
                    .filter(|part| part.is_named() && !part.kind().ends_with("comment"))
                    .count()
            })
        },
        |(_, formals)| formals.len(),
    );
    let leading = if creation.kind() == "enum_constant" {
        2
    } else {
        usize::from(crate::java::javac::outer_instance(context.resolver, creation).is_some())
    } + usize::from(
        creation.kind() == "object_creation_expression" && creation.child(0).is_some_and(|first| first.kind() != "new"),
    );
    let names = called.map_or_default(|(call, _)| call.method.names.clone());
    let mut found = Vec::new();
    for (at, kind) in types.into_iter().enumerate() {
        if (leading..leading + passed).contains(&at) {
            let at = at - leading;
            let name = names.get(at).cloned().unwrap_or_else(|| format!("arg{at}"));
            found.push(Parameter {
                name,
                kind: kind.unwrap_or_else(|| Type::class("?")),
                used: false,
            });
        } else {
            found.push(hidden("$hidden", kind));
        }
    }
    found
}

/// Whether a parameter's class name starts with the class's own, which makes SpotBugs pass the constructor by.
fn skipped(context: &Context, own: &str, parameters: &[Parameter]) -> bool {
    let binary = names::binary(context, own);
    parameters.iter().any(|parameter| {
        let mut kind = &parameter.kind;
        while let Type::Array(element) = kind {
            kind = element;
        }
        matches!(kind, Type::Class(name, _) if names::binary(context, name).starts_with(&binary))
    })
}

/// The parameter SpotBugs names for an uninitialized read of a field of type `kind`, if one stands out.
fn meant<'p>(parameters: &'p [Parameter], field: &str, kind: &Type) -> Option<&'p Parameter> {
    let same: Vec<&Parameter> = parameters.iter().filter(|parameter| parameter.kind == *kind).collect();
    let unused: Vec<&&Parameter> = same.iter().filter(|parameter| !parameter.used).collect();
    let nearest = unused
        .iter()
        .map(|parameter| edit_distance(&parameter.name, field))
        .min();
    let closest: Vec<&&&Parameter> = unused
        .iter()
        .filter(|parameter| Some(edit_distance(&parameter.name, field)) == nearest)
        .collect();
    if let [only] = closest.as_slice() {
        return Some(only);
    }
    let close: Vec<&&Parameter> = same
        .iter()
        .filter(|parameter| edit_distance(&parameter.name, field) <= 2)
        .collect();
    if let [only] = close.as_slice() {
        Some(only)
    } else {
        None
    }
}

pub fn uninitialized<'a>(context: &Context<'a>, class: Node<'a>) {
    let anonymous = matches!(class.kind(), "object_creation_expression" | "enum_constant");
    if !context.wants(&[PATTERN]) || !(anonymous || matches!(class.kind(), "class_declaration" | "enum_declaration")) {
        return;
    }
    let Some(own) = context.resolver.scope.names.get(&class.id()) else {
        return;
    };
    let Some(body) = class
        .child_by_field_name("body")
        .or_else(|| children(class).into_iter().find(|part| part.kind() == "class_body"))
    else {
        return;
    };
    let members = place::members(body);
    let initializers: Vec<Node> = members
        .iter()
        .copied()
        .filter(|member| match member.kind() {
            "field_declaration" => !crate::java::helpers::has_modifier(*member, "static"),
            kind => kind == "block",
        })
        .collect();
    let mut constructors: Vec<Option<Node>> = members
        .iter()
        .copied()
        .filter(|member| member.kind() == "constructor_declaration")
        .map(Some)
        .collect();
    if constructors.is_empty() {
        constructors.push(None);
    }
    for constructor in constructors {
        if constructor.is_some_and(calls_this_first) {
            continue;
        }
        let parameters = if anonymous {
            anonymous_parameters(context, class)
        } else {
            parameters(context, class, constructor)
        };
        if skipped(context, own, &parameters) {
            continue;
        }
        let label = if anonymous {
            Some(names::anonymous(context, own, class))
        } else {
            statements::member_label(context, own, class, constructor.unwrap_or(class))
        };
        if let Some(label) = label {
            for read in early_reads(context, own, constructor, &initializers) {
                report(context, own, (&label, &parameters), &read);
            }
        }
    }
}

/// The reads of fields not set yet, when a constructor runs with the initializers of its class.
fn early_reads<'a>(
    context: &Context<'a>,
    own: &str,
    constructor: Option<Node<'a>>,
    initializers: &[Node<'a>],
) -> Vec<walk::Read<'a>> {
    let mut statements: Vec<Node> = constructor
        .and_then(|constructor| constructor.child_by_field_name("body"))
        .map_or_default(children);
    let first = statements
        .iter()
        .position(|part| part.kind() == "explicit_constructor_invocation")
        .map_or(0, |at| at + 1);
    let rest = statements.split_off(first);
    let mut walk = walk::Walk::new(context, own);
    for part in statements.into_iter().chain(initializers.iter().copied()).chain(rest) {
        walk.visit(part);
    }
    walk.found
}

fn report(context: &Context, own: &str, (label, parameters): (&str, &[Parameter]), read: &walk::Read) {
    let Some((_, field)) = context.resolver.index.field(own, &read.field) else {
        return;
    };
    let is_read = reads::field_is_read(context, own, &read.field, read.node);
    let (symbol, priority) = match meant(parameters, &read.field, &field.kind) {
        Some(parameter) => (place::variable(label, &parameter.name), if is_read { 1 } else { 2 }),
        None if read.tested || !is_read => return,
        None => (place::member(context, own, &read.field), 2),
    };
    context.report_listed(
        PATTERN,
        read.node,
        context.line(read.node),
        format!("Uninitialized read of {} in {label}", read.field),
        symbol,
        priority,
        vec![read.field.clone(), label.to_string()],
    );
}
