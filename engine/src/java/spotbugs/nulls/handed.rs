//! A value that may be null handed to a parameter the called method dereferences: NP_NULL_PARAM_DEREF when it only
//! may be null, else NP_NULL_PARAM_DEREF_NONVIRTUAL for a call only one method answers (static, private, a
//! constructor, `super.`) and NP_NULL_PARAM_DEREF_ALL_TARGETS_DANGEROUS for the rest. As SpotBugs' SARIF gives
//! them: the place is the local variable or field that held the value, under the called method for a local, or the
//! called method when the value has no name (a literal, a value that met another at a join); the arguments are the
//! called method and the calling one (the other way round for the non-virtual pattern). The called method is named
//! under the class that declares it, not the one it is called on, with the parameters javac gives it. The priority
//! is that of the dereference of a value null on some path (`priority`); a certain null is high, medium inside a
//! `try` that catches it, and medium for every call that other methods could answer.
use super::super::{Context, names};
use super::effects::Unit;
use super::forward::{Flow, NULL, Site};
use super::paths::strip;
use super::{ALL_TARGETS, NONVIRTUAL, PARAMETER, priority};
use crate::engine::source::{children, parent, walk};
use crate::java::javac;
use crate::java::types::expr::{Binding, Call, Receiver};
use crate::java::types::model::{Type, flag};
use tree_sitter::Node;

/// A call handed a value its callee dereferences.
pub struct Passed {
    /// The pattern for a value that is certainly null: `NP_NULL_PARAM_DEREF_NONVIRTUAL` for a call that cannot be
    /// redirected, `NP_NULL_PARAM_DEREF_ALL_TARGETS_DANGEROUS` for one that can. A value that only may be null is
    /// `NP_NULL_PARAM_DEREF` whichever the call.
    pub certain: &'static str,
    /// The called method as the message and the arguments name it (`named`).
    pub callee: String,
    /// The called method under the class that declares it (`declared`), and that as the place shows it.
    pub placed: String,
    pub shown: String,
    /// For a method another class declares called on `this`, the class of `this` (`inherited_on_this`).
    pub inherited: Option<String>,
    /// Whether the callee is a static method.
    pub on_static: bool,
}

pub fn report(context: &Context, unit: &Unit, flow: &Flow, first: &Site, label: &str, at: usize) {
    let Some(Passed {
        certain,
        callee,
        placed,
        shown,
        inherited,
        on_static,
    }) = unit.parameter_calls.get(&first.at.id())
    else {
        return;
    };
    let (pattern, message, level) = if first.tag != NULL {
        let message = format!("Null passed for non-null parameter of {callee} in {label}");
        (PARAMETER, message, priority::of(unit, flow, first))
    } else if *certain == NONVIRTUAL {
        let message = format!("Non-virtual method call in {label} passes null for non-null parameter of {callee}");
        (
            NONVIRTUAL,
            message,
            if priority::caught(unit, first.at) { 2 } else { 1 },
        )
    } else {
        (
            ALL_TARGETS,
            format!("Null passed for non-null parameter of {callee} in {label}"),
            2,
        )
    };
    let reader = names::binary(context, unit.finder.class);
    let package = names::package_of(&reader);
    // A value the message of a dereference would call "null" has no name here either.
    let unnamed = first.tag != NULL && super::shown(unit, &flow.origins[first.origin as usize], first) == "null";
    let named = first
        .named
        .filter(|_| !first.phi && !unnamed)
        .map(|path| &unit.finder.all[path]);
    // A field of `this` certainly null, handed to a method another class declares called on `this`, is not named
    // when the code writes the field other than while building the object; nor is a static field certainly null
    // handed to a static method when the code writes it outside the static initializers of its class.
    let hidden = |path: &super::paths::Path| {
        if path.static_field {
            let name = path.full.rsplit('.').next().unwrap_or_default();
            return *on_static && outside_building(context, &path.owner, name, true);
        }
        let Some((receiver, name)) = inherited.as_deref().zip(path.key.strip_prefix("this.")) else {
            return false;
        };
        let declaring = context
            .resolver
            .index
            .field(receiver, name)
            .map(|(class, _)| class.name.clone());
        !name.contains('.') && declaring.is_some_and(|declaring| outside_building(context, &declaring, name, false))
    };
    let named = named.filter(|path| !(first.tag == NULL && path.field && hidden(path)));
    let place = match (named, assigned(unit, first)) {
        (Some(path), _) if path.field => format!("member:{}", path.full),
        (Some(path), _) => format!(
            "{}|{package}",
            crate::java::spotbugs::place::variable(placed, &path.shown)
        ),
        (None, Some(local)) => format!("{}|{package}", crate::java::spotbugs::place::variable(placed, &local)),
        (None, None) => format!("{}|{package}@{shown}", crate::java::spotbugs::place::function(placed)),
    };
    let arguments = if pattern == NONVIRTUAL {
        vec![label.to_string(), callee.clone()]
    } else {
        vec![callee.clone(), label.to_string()]
    };
    context.report_listed(pattern, first.at, at, message, place, level, arguments);
}

/// The local an argument such as `o = null` assigns: SpotBugs names the value after it.
fn assigned(unit: &Unit, first: &Site) -> Option<String> {
    let argument = super::paths::strip(first.of);
    let left = (argument.kind() == "assignment_expression")
        .then(|| argument.child_by_field_name("left"))
        .flatten()?;
    (left.kind() == "identifier").then(|| unit.finder.context.text(left).to_string())
}

/// The called method as the message names it: a JDK method under the class its row of the JDK table was found for,
/// looking from the class the call is made on up (`java.io.BufferedWriter.write(String)`), any other under the
/// class that declares it.
pub fn named(context: &Context, call: &Call, declared: &str) -> String {
    let method = &call.method;
    let jdk = (method.name != "<init>" && !context.project.sources.contains_key(&call.declaring))
        .then(|| super::jdk::dereferenced_on(context.resolver.index, call))
        .flatten();
    match jdk {
        Some(owner) => crate::java::spotbugs::idioms::called(context, &owner, &method.name, &method.parameters),
        None => declared.to_string(),
    }
}

/// The called method as SpotBugs names it: under the class that declares it. A constructor takes the parameters
/// javac writes: the name and position of an enum constant first, or the instance around an inner class or a local
/// class made in an instance place, then those written, then what a local class takes from its method.
pub fn declared(context: &Context, call: &Call, step: Node) -> String {
    let method = &call.method;
    if method.name != "<init>" {
        return crate::java::spotbugs::idioms::called(context, &call.declaring, &method.name, &method.parameters);
    }
    let bodied =
        step.kind() == "object_creation_expression" && children(step).iter().any(|part| part.kind() == "class_body");
    if let Some(made) = context.resolver.scope.names.get(&step.id()).filter(|_| bodied) {
        return names::anonymous(context, made, step);
    }
    let resolver = context.resolver;
    let local = context
        .classes
        .get(&call.declaring)
        .copied()
        .filter(|class| javac::declared_locally(*class));
    let mut shown: Vec<String> = Vec::new();
    if resolver
        .index
        .get(&call.declaring)
        .is_some_and(|info| info.flags & flag::ENUM != 0)
    {
        shown.extend(["String".to_string(), "int".to_string()]);
    } else if let Some(local) = local {
        let outer = javac::outer_instance(resolver, local);
        shown.extend(outer.map(|outer| names::short(&names::binary(context, &outer)).to_string()));
    } else if javac::inner_class(resolver, &call.declaring) {
        let outer = call.declaring.rsplit_once('.').map_or("", |(outer, _)| outer);
        shown.push(names::short(&names::binary(context, outer)).to_string());
    }
    shown.extend(method.parameters.iter().map(|kind| names::simple(context, kind)));
    if let Some(local) = local {
        let taken = context.compiled().local_class_extras(resolver, local);
        let simple = |kind: &Option<Type>| {
            kind.as_ref()
                .map_or_else(|| "?".to_string(), |kind| names::simple(context, kind))
        };
        shown.extend(taken.iter().map(simple));
    }
    let binary = names::binary(context, &call.declaring);
    let binary = binary
        .strip_prefix("java.lang.")
        .filter(|rest| !rest.contains('.'))
        .unwrap_or(&binary);
    format!("new {binary}({})", shown.join(", "))
}

/// The class of `this` when an instance method that another class declares is called on it, or on the instance of
/// a class around it (`inst(..)`, `this.inst(..)`, `Outer.this.inst(..)`; not `super.inst(..)`).
pub fn inherited_on_this(step: Node, call: &Call) -> Option<String> {
    if step.kind() != "method_invocation" || call.method.is_static {
        return None;
    }
    let on_this = match step.child_by_field_name("object").map(strip) {
        None => true,
        Some(object) if object.kind() == "this" => true,
        Some(object) => {
            object.kind() == "field_access"
                && object
                    .child_by_field_name("field")
                    .is_some_and(|field| field.kind() == "this")
        }
    };
    match &call.receiver {
        Type::Class(name, _) if on_this && *name != call.declaring => Some(name.clone()),
        _ => None,
    }
}

/// The members a write can sit in, the first met on the way up deciding whether it builds the object.
const AROUND: &[&str] = &[
    "constructor_declaration",
    "compact_constructor_declaration",
    "method_declaration",
    "lambda_expression",
    "static_initializer",
    "class_body",
];

/// Whether the code writes a field anywhere but while building the object: outside the constructors and instance
/// initializers of the class that declares it, or to another object than the one being built; for a static field,
/// outside the static initializers of its class. Read from the file that declares the field and the file analysed.
fn outside_building(context: &Context, declaring: &str, name: &str, statics: bool) -> bool {
    if in_file(context, declaring, name, statics) {
        return true;
    }
    if context.classes.contains_key(declaring) {
        return false;
    }
    context
        .elsewhere
        .within(context.project, declaring, |other| {
            in_file(other, declaring, name, statics)
        })
        .unwrap_or(false)
}

fn in_file(context: &Context, declaring: &str, name: &str, statics: bool) -> bool {
    let mut found = false;
    walk(context.file.tree.root_node(), |node| {
        if found {
            return;
        }
        let target = match node.kind() {
            "assignment_expression" => node.child_by_field_name("left"),
            "update_expression" => node.named_child(0),
            _ => None,
        };
        found = target
            .map(strip)
            .is_some_and(|target| outside(context, target, declaring, name, statics));
    });
    found
}

/// Whether `target` is the field, written other than to `this` in a constructor or instance initializer of its class,
/// or for a static field other than in a static initializer of its class.
fn outside(context: &Context, target: Node, declaring: &str, name: &str, statics: bool) -> bool {
    let resolver = context.resolver;
    let through_this = match target.kind() {
        "identifier" if context.text(target) == name => match resolver.binding(target, name) {
            Some(Binding::Field(_, class, _)) if class.name == declaring => true,
            _ => return false,
        },
        "field_access" => {
            let field = target.child_by_field_name("field");
            let object = target.child_by_field_name("object").map(strip);
            if field.is_none_or(|field| context.text(field) != name) {
                return false;
            }
            let Some(object) = object else { return false };
            let owner = match resolver.receiver(object) {
                Some(Receiver::Static(owner)) => owner,
                Some(Receiver::Value(Type::Class(owner, _))) => owner,
                _ => return false,
            };
            if !resolver
                .index
                .field(&owner, name)
                .is_some_and(|(class, _)| class.name == declaring)
            {
                return false;
            }
            object.kind() == "this"
        }
        _ => return false,
    };
    let Some(member) = crate::engine::source::ancestor(target, AROUND) else {
        return true;
    };
    let building = if statics {
        member.kind() == "static_initializer"
    } else {
        matches!(
            member.kind(),
            "constructor_declaration" | "compact_constructor_declaration"
        ) || member.kind() == "class_body" && parent(target).is_some_and(|_| initializer_block(target, member))
    };
    let own = parent(member)
        .and_then(|holder| {
            if member.kind() == "class_body" {
                Some(holder)
            } else {
                parent(holder)
            }
        })
        .and_then(|class| context.resolver.scope.names.get(&class.id()))
        .is_some_and(|class| class == declaring);
    !((through_this || statics) && building && own)
}

/// Whether the write sits in an instance initializer block right in the class body.
fn initializer_block(target: Node, body: Node) -> bool {
    let mut current = parent(target);
    let mut last = target;
    while let Some(at) = current {
        if at.id() == body.id() {
            return last.kind() == "block";
        }
        last = at;
        current = parent(at);
    }
    false
}
